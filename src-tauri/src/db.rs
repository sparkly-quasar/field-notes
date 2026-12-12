// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Local SQLite store for the harm-reduction journal: substances the user
//! catalogues, experiences, the doses taken during them, and a live timeline.
//! Everything stays on-device. Timestamps are ISO-8601 strings supplied by the
//! frontend; `created_at` columns default to SQLite's clock.

use crate::pw::PwInfo;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Open (creating if needed) the journal database at `path` and run migrations.
/// `key` is the SQLCipher passphrase; pass `None` (or an empty string) for an
/// unencrypted database. Existing plaintext journals keep working with `None`.
pub fn open(path: &Path, key: Option<&str>) -> rusqlite::Result<Connection> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let conn = Connection::open(path)?;
    if let Some(k) = key {
        if !k.is_empty() {
            // SQLCipher: the key must be applied before any other DB access.
            conn.pragma_update(None, "key", k)?;
        }
    }
    // Validate the key (and that this is a database) before migrating: a wrong
    // key surfaces here as "file is not a database".
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.execute_batch(SCHEMA)?;
    conn.execute_batch(crate::plans::SCHEMA)?;
    crate::plans::migrate(&conn)?;
    // Migration: `kind` postdates v0.5 journals. CREATE TABLE IF NOT EXISTS won't
    // touch an existing table, so add the column when it's missing.
    let has_kind: i64 = conn.query_row(
        "SELECT COUNT(*) FROM pragma_table_info('experiences') WHERE name = 'kind'",
        [],
        |r| r.get(0),
    )?;
    if has_kind == 0 {
        conn.execute_batch("ALTER TABLE experiences ADD COLUMN kind TEXT NOT NULL DEFAULT 'session'")?;
    }
    // Migration (v0.15): "doesn't need a write-up".
    let has_skip: i64 = conn.query_row(
        "SELECT COUNT(*) FROM pragma_table_info('experiences') WHERE name = 'writeup_skipped'",
        [],
        |r| r.get(0),
    )?;
    if has_skip == 0 {
        conn.execute_batch("ALTER TABLE experiences ADD COLUMN writeup_skipped INTEGER NOT NULL DEFAULT 0")?;
    }
    // Migration (v0.35): a trip report kept as someone's sitter.
    let has_sitting: i64 = conn.query_row(
        "SELECT COUNT(*) FROM pragma_table_info('experiences') WHERE name = 'sitting'",
        [],
        |r| r.get(0),
    )?;
    if has_sitting == 0 {
        conn.execute_batch("ALTER TABLE experiences ADD COLUMN sitting INTEGER NOT NULL DEFAULT 0")?;
    }
    // Migration (v0.24): what a dose was (form, per-capsule amount, an edible's
    // estimate). All default to "not said", so older doses read as before.
    for (col, ty) in [
        ("form", "TEXT NOT NULL DEFAULT ''"),
        ("per_unit", "REAL"),
        ("per_unit_unit", "TEXT NOT NULL DEFAULT ''"),
        ("unit_label", "TEXT NOT NULL DEFAULT ''"),
        ("estimate", "REAL"),
        ("estimate_unit", "TEXT NOT NULL DEFAULT ''"),
        // v0.40: which strain (cultivar) a mushroom or truffle dose was.
        ("strain", "TEXT NOT NULL DEFAULT ''"),
    ] {
        let has: i64 = conn.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('doses') WHERE name = ?1",
            [col],
            |r| r.get(0),
        )?;
        if has == 0 {
            conn.execute_batch(&format!("ALTER TABLE doses ADD COLUMN {col} {ty}"))?;
        }
    }
    // One-time cleanup (v0.13.3): "Sync journal to server" in v0.12–v0.13.2 could
    // copy an entry the server already had, leaving it in the journal twice. The
    // first open after updating removes exact copies; later syncs check first.
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version < 1 {
        remove_duplicate_experiences(&conn)?;
        conn.pragma_update(None, "user_version", 1)?;
    }
    Ok(conn)
}

/// Is the database file at `path` encrypted? A plaintext (or absent) DB opens and
/// reads its schema without a key; an encrypted one fails to until keyed.
pub fn is_encrypted(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    match Connection::open(path) {
        Ok(conn) => conn
            .query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
            .is_err(),
        Err(_) => true,
    }
}

fn sql_quote(s: &str) -> String {
    s.replace('\'', "''")
}

/// Convert the journal file between plaintext and encrypted (or change its key)
/// using SQLCipher's `sqlcipher_export`. `from_key`/`to_key` are `None`/empty for
/// plaintext. The connection to `path` must be closed before calling this.
pub fn convert(path: &Path, from_key: Option<&str>, to_key: Option<&str>) -> Result<(), String> {
    let stringify = |e: rusqlite::Error| e.to_string();
    let src = Connection::open(path).map_err(stringify)?;
    if let Some(k) = from_key {
        if !k.is_empty() {
            src.pragma_update(None, "key", k).map_err(stringify)?;
        }
    }
    // Validate we can read the source (correct current key).
    src.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(stringify)?;

    let tmp = path.with_extension("convert-tmp");
    let _ = std::fs::remove_file(&tmp);
    let tmp_q = sql_quote(&tmp.to_string_lossy());
    let key_q = sql_quote(to_key.unwrap_or(""));
    src.execute_batch(&format!("ATTACH DATABASE '{tmp_q}' AS target KEY '{key_q}';"))
        .map_err(stringify)?;
    src.query_row("SELECT sqlcipher_export('target')", [], |_| Ok(())).map_err(stringify)?;
    src.execute_batch("DETACH DATABASE target;").map_err(stringify)?;
    drop(src);

    // Replace the original with the freshly-exported file, clearing stale WAL/SHM.
    let _ = std::fs::remove_file(path.with_extension("db-wal"));
    let _ = std::fs::remove_file(path.with_extension("db-shm"));
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

/// Write a clean single-file copy of the live database to `dest` (same encryption
/// state and key as the source). Uses VACUUM INTO so committed WAL data is included.
pub fn backup_to(conn: &Connection, dest: &Path) -> rusqlite::Result<()> {
    let _ = std::fs::remove_file(dest);
    conn.execute("VACUUM INTO ?1", params![dest.to_string_lossy()])?;
    Ok(())
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS substances (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE,
    aliases     TEXT NOT NULL DEFAULT '[]',   -- JSON array
    category    TEXT NOT NULL DEFAULT '',
    classes     TEXT NOT NULL DEFAULT '[]',   -- JSON array of interaction classes
    dose_note   TEXT NOT NULL DEFAULT '',
    notes       TEXT NOT NULL DEFAULT '',
    user_added  INTEGER NOT NULL DEFAULT 1,
    contributed INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS experiences (
    id          INTEGER PRIMARY KEY,
    -- 'session' (a drug session: doses, timeline, the works) or 'note' (a plain
    -- journal entry: title, body, date — nothing else). Explicit, never inferred:
    -- a session with no doses logged *yet* is still a session.
    kind        TEXT NOT NULL DEFAULT 'session',
    title       TEXT NOT NULL DEFAULT '',
    intention   TEXT NOT NULL DEFAULT '',
    setting     TEXT NOT NULL DEFAULT '',
    notes       TEXT NOT NULL DEFAULT '',
    rating      INTEGER,
    started_at  TEXT NOT NULL,
    ended_at    TEXT,
    created_at  TEXT NOT NULL DEFAULT (datetime('now')),
    -- The person said this one doesn't need a write-up (owner's decision
    -- 2026-10-02: a reflection is never owed). A preference, not content, so it
    -- is left out of `fingerprint`.
    writeup_skipped INTEGER NOT NULL DEFAULT 0,
    -- Kept as a sitter: the doses in it are the person being sat for, not the
    -- journal's owner. They count for that report's own arcs and warnings, and
    -- never toward the owner's: not what's active in them, not their combination
    -- checks, not Stats.
    sitting     INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS doses (
    id             INTEGER PRIMARY KEY,
    experience_id  INTEGER NOT NULL REFERENCES experiences(id) ON DELETE CASCADE,
    substance_id   INTEGER REFERENCES substances(id) ON DELETE SET NULL,
    substance_name TEXT NOT NULL,
    amount         REAL,
    unit           TEXT NOT NULL DEFAULT 'mg',
    route          TEXT NOT NULL DEFAULT '',
    taken_at       TEXT NOT NULL,
    note           TEXT NOT NULL DEFAULT '',
    -- What the dose was, beyond amount and unit (see `DoseDetail`). Added in
    -- v0.24; older journals get them from the migration in `open`.
    form           TEXT NOT NULL DEFAULT '',
    per_unit       REAL,
    per_unit_unit  TEXT NOT NULL DEFAULT '',
    unit_label     TEXT NOT NULL DEFAULT '',
    estimate       REAL,
    estimate_unit  TEXT NOT NULL DEFAULT '',
    -- Added in v0.40: the strain of a mushroom or truffle dose ("Golden Teacher").
    strain         TEXT NOT NULL DEFAULT ''
);

-- Named capsules (or pills, tabs) and how much each holds, per substance: "00
-- caps, 0.45 g". Picked when logging; the dose keeps its own copy of the amount,
-- so editing or deleting a kind never changes a past dose.
CREATE TABLE IF NOT EXISTS unit_kinds (
    id             INTEGER PRIMARY KEY,
    substance      TEXT NOT NULL,
    label          TEXT NOT NULL,
    per_unit       REAL NOT NULL,
    per_unit_unit  TEXT NOT NULL,
    created_at     TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE (substance, label)
);

-- How long a substance lasts, in the person's own words, for one the dose
-- reference has no timings for: a route and its stages, as `MyTimings` in JSON.
-- `pw_lookup` fills only the timings the reference leaves empty.
CREATE TABLE IF NOT EXISTS my_refs (
    name           TEXT PRIMARY KEY COLLATE NOCASE,
    data           TEXT NOT NULL,
    updated_at     TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Substances already asked about on a dose receipt (unknowns.rs): what kind of
-- drug, how long it lasts. Answered or skipped, each is asked once.
CREATE TABLE IF NOT EXISTS substance_asked (
    name           TEXT PRIMARY KEY COLLATE NOCASE,
    at             TEXT NOT NULL DEFAULT (datetime('now'))
);

-- What the person chose to do with each suggestion for the reference (`suggest.rs`):
-- `key` is "timings:<name>" or "substance:<name>"; `content` is exactly what was
-- offered, so an edit afterwards is noticed; `state` is 'shared' (they opened the
-- prefilled issue) or 'private' (never offer it again). Nothing is sent from here.
CREATE TABLE IF NOT EXISTS ref_suggestions (
    key            TEXT PRIMARY KEY,
    content        TEXT NOT NULL,
    state          TEXT NOT NULL
);

-- Small facts about the person the journal is for, kept with the journal so the
-- phone and the computer agree: `bedtime` ("23:00", "varies", or "skip" once
-- asked and skipped; absent until asked).
CREATE TABLE IF NOT EXISTS journal_settings (
    key            TEXT PRIMARY KEY,
    value          TEXT NOT NULL
);

-- How the person slept, when they've asked to be asked (step 6 of the
-- dose-aware Stats plan): one 1-to-5 rating per night, `night` being the local
-- date of the evening ("2026-10-05" is the night of the 5th into the 6th).
CREATE TABLE IF NOT EXISTS sleep_log (
    night          TEXT PRIMARY KEY,
    rating         INTEGER NOT NULL,
    logged_at      TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Which dependence notes (patterns.rs) have been shown after logging, so each
-- appears once; it stays on the substance's Stats page while it holds.
CREATE TABLE IF NOT EXISTS pattern_notes_seen (
    substance      TEXT NOT NULL,
    key            TEXT NOT NULL,
    at             TEXT NOT NULL,
    PRIMARY KEY (substance, key)
);

-- How each substance is taken (kinds.rs): '' as experiences, 'routine', or
-- 'as_needed'; and what's been asked about it, so a question is never nagged.
CREATE TABLE IF NOT EXISTS substance_kinds (
    substance          TEXT PRIMARY KEY,
    kind               TEXT NOT NULL DEFAULT '',
    as_needed_asked    INTEGER NOT NULL DEFAULT 0,
    routine_no_at      TEXT,
    routine_no_amount  REAL,
    routine_no_minute  INTEGER,
    snooze_until       TEXT
);

CREATE TABLE IF NOT EXISTS timeline_events (
    id             INTEGER PRIMARY KEY,
    experience_id  INTEGER NOT NULL REFERENCES experiences(id) ON DELETE CASCADE,
    at             TEXT NOT NULL,
    note           TEXT NOT NULL DEFAULT '',
    mood           TEXT NOT NULL DEFAULT '',
    intensity      INTEGER
);

-- Cached DoseWiki reference data (CC0 public domain). One row per substance;
-- `data` is a serialized pw::PwInfo, loaded from the bundled offline snapshot.
CREATE TABLE IF NOT EXISTS pw_substances (
    name       TEXT PRIMARY KEY,
    data       TEXT NOT NULL,
    fetched_at TEXT NOT NULL DEFAULT (datetime('now'))
);
"#;

/// The schema, for tests in sibling modules that build an in-memory DB directly.
#[cfg(test)]
pub(crate) fn schema_for_tests() -> &'static str {
    SCHEMA
}

// ---------- models ----------

#[derive(Debug, Clone, Serialize)]
pub struct Substance {
    pub id: i64,
    pub name: String,
    pub aliases: Vec<String>,
    pub category: String,
    pub classes: Vec<String>,
    pub dose_note: String,
    pub notes: String,
    pub user_added: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Dose {
    pub id: i64,
    pub experience_id: i64,
    pub substance_id: Option<i64>,
    pub substance_name: String,
    pub amount: Option<f64>,
    pub unit: String,
    pub route: String,
    pub taken_at: String,
    pub note: String,
    #[serde(flatten)]
    pub detail: DoseDetail,
    /// What this amount tends to do, for the few substances whose effects change
    /// with the amount (`field_notes_core::profiles`). Worked out when read,
    /// never stored.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<field_notes_core::profiles::Profile>,
}

/// What a dose was, beyond its amount and unit (dose-aware Stats, step 2 in
/// ROADMAP.md). Every field defaults to "not said", which is how every dose
/// logged before v0.24 reads. Flattened into [`Dose`], [`DoseInput`] and
/// [`DoseUpdate`], so on the wire these are plain fields next to `unit`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DoseDetail {
    /// See `stats::FORMS`: fresh, dried, powdered or edible for mushrooms; leaf,
    /// extract or 7-oh for kratom. Empty when not said (mushrooms then read as
    /// dried, kratom as leaf).
    pub form: String,
    /// For a counted unit (capsule, pill, tab): how much one holds, as it was
    /// when the dose was logged.
    pub per_unit: Option<f64>,
    pub per_unit_unit: String,
    /// The capsule kind's name when it was logged ("00 caps"), if one was picked.
    pub unit_label: String,
    /// An edible's estimated content, for the whole dose: grams of dried
    /// mushroom (`"g"`) or mg of psilocybin (`"mg psilocybin"`). Never converted
    /// between the two.
    pub estimate: Option<f64>,
    pub estimate_unit: String,
    /// The strain of a psilocybin mushroom or truffle dose, as the person wrote
    /// it ("Golden Teacher", "Penis Envy"). Free text: it's a note about the
    /// batch, never read against dose ranges. Empty when not said.
    pub strain: String,
}

impl DoseDetail {
    pub fn is_empty(&self) -> bool {
        *self == DoseDetail::default()
    }
}

/// A `doses` row, from `SELECT *`.
fn dose_from_row(r: &rusqlite::Row) -> rusqlite::Result<Dose> {
    Ok(Dose {
        id: r.get("id")?,
        experience_id: r.get("experience_id")?,
        substance_id: r.get("substance_id")?,
        substance_name: r.get("substance_name")?,
        amount: r.get("amount")?,
        unit: r.get("unit")?,
        route: r.get("route")?,
        taken_at: r.get("taken_at")?,
        note: r.get("note")?,
        detail: DoseDetail {
            form: r.get("form")?,
            per_unit: r.get("per_unit")?,
            per_unit_unit: r.get("per_unit_unit")?,
            unit_label: r.get("unit_label")?,
            estimate: r.get("estimate")?,
            estimate_unit: r.get("estimate_unit")?,
            strain: r.get("strain")?,
        },
        profile: None,
    })
}

/// `d` with its dose profile. Capsules with an amount each count as their
/// weight in all.
pub(crate) fn profiled(conn: &Connection, mut d: Dose) -> Dose {
    d.profile = profile_for(
        conn, &d.substance_name, d.amount, &d.unit, &d.route, &d.detail.form, d.detail.per_unit, &d.detail.per_unit_unit,
    );
    d
}

/// A dose as the profile context needs it: its name, when, and its profile.
pub(crate) struct ProfiledDose {
    pub name: String,
    pub at_min: Option<f64>,
    pub profile: Option<field_notes_core::profiles::Profile>,
}

/// The dose profile for a dose described by its parts (the wider check's doses
/// arrive this way). Capsules with an amount each count as their weight in all.
#[allow(clippy::too_many_arguments)]
pub(crate) fn profile_for(
    conn: &Connection,
    name: &str,
    amount: Option<f64>,
    unit: &str,
    route: &str,
    form: &str,
    per_unit: Option<f64>,
    per_unit_unit: &str,
) -> Option<field_notes_core::profiles::Profile> {
    let counted = per_unit.is_some() && !crate::stats::is_mass_unit(unit);
    let (amount, unit) = if counted { (amount.zip(per_unit).map(|(n, e)| n * e), per_unit_unit) } else { (amount, unit) };
    field_notes_core::profiles::profile(&DbRef(conn), name, amount, unit, route, form)
}

/// What doses' amounts add to the checker (`field_notes_core::profiles`): each
/// dose's own caution (diphenhydramine at deliriant amounts, DXM's third plateau
/// and up), and for kratom, what it's doing alongside whatever else was taken
/// within six hours of it. Used by an entry's own check and by the wider check
/// across entries, so both say the same. Only ever adds: a profile never softens
/// or removes a warning.
pub(crate) fn profile_context(conn: &Connection, doses: &[ProfiledDose], warnings: &mut Vec<crate::interactions::Warning>) {
    use crate::interactions::Warning;
    let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
    for d in doses {
        let Some(p) = &d.profile else { continue };
        if let Some(c) = &p.caution {
            if !warnings.iter().any(|w| w.message == *c && same(&w.a, &d.name)) {
                warnings.push(Warning { severity: "caution", a: d.name.clone(), b: String::new(), message: c.clone(), advice: vec![] });
            }
        }
        if !same(&d.name, "kratom") {
            continue;
        }
        for o in doses {
            if same(&o.name, "kratom") {
                continue;
            }
            let near = match (d.at_min, o.at_min) {
                (Some(a), Some(b)) => (a - b).abs() <= 360.0,
                _ => true,
            };
            if !near {
                continue;
            }
            let classes = classes_for(conn, &o.name);
            let has = |c: &str| classes.iter().any(|x| x == c);
            let (extra, severity) = match p.key.as_str() {
                "opioid" if has("depressant") || has("opioid") || has("benzodiazepine") => (
                    "At this amount kratom acts more like an opioid, which adds to the sedation and slowed breathing.",
                    "caution",
                ),
                "stimulating" if has("stimulant") => (
                    "At this amount kratom tends to be stimulating, though on its own it doesn't usually raise anxiety. With another stimulant, some people find it takes the edge off and need less of the stimulant; for others the effects add up: irritability, anxiety and trouble sleeping. If you combine them, start with less of each.",
                    "note",
                ),
                _ => continue,
            };
            let pair = |w: &Warning| (same(&w.a, &d.name) && same(&w.b, &o.name)) || (same(&w.b, &d.name) && same(&w.a, &o.name));
            if warnings.iter().any(pair) {
                for w in warnings.iter_mut().filter(|w| pair(w)) {
                    if !w.message.contains(extra) {
                        w.message = format!("{} {extra}", w.message.trim_end());
                    }
                }
            } else {
                warnings.push(Warning { severity, a: d.name.clone(), b: o.name.clone(), message: extra.into(), advice: vec![] });
            }
        }
    }
}

/// [`profile_context`] for one entry's doses.
fn add_profile_context(conn: &Connection, experience_id: i64, warnings: &mut Vec<crate::interactions::Warning>) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare("SELECT * FROM doses WHERE experience_id = ?1")?;
    let doses: Vec<ProfiledDose> = stmt
        .query_map([experience_id], dose_from_row)?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|d| {
            let at_min = crate::stats::parse_ts(&d.taken_at).map(|t| t.timestamp() as f64 / 60.0);
            let d = profiled(conn, d);
            ProfiledDose { name: d.substance_name, at_min, profile: d.profile }
        })
        .collect();
    profile_context(conn, &doses, warnings);
    Ok(())
}

/// A named capsule (or pill, tab) for one substance and how much each holds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitKind {
    #[serde(default)]
    pub id: i64,
    /// The substance it's for, as its name means (`names.rs`), lowercased.
    #[serde(default)]
    pub substance: String,
    pub label: String,
    pub per_unit: f64,
    pub per_unit_unit: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TimelineEvent {
    pub id: i64,
    pub experience_id: i64,
    pub at: String,
    pub note: String,
    pub mood: String,
    pub intensity: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Experience {
    pub id: i64,
    /// `'session'` or `'note'`. Set at creation and never changed by edits.
    pub kind: String,
    pub title: String,
    pub intention: String,
    pub setting: String,
    pub notes: String,
    pub rating: Option<i64>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub created_at: String,
    /// Marked as not needing a write-up. It leaves "Waiting for a write-up".
    pub writeup_skipped: bool,
    /// Kept as a sitter, for someone else: its doses aren't the person's own.
    pub sitting: bool,
}

/// An experience plus the substances used in it — for list views.
#[derive(Debug, Clone, Serialize)]
pub struct ExperienceSummary {
    #[serde(flatten)]
    pub experience: Experience,
    pub substances: Vec<String>,
    pub dose_count: i64,
    /// Whether, once ended, it asks for a write-up by default: it has something in
    /// it from [`crate::stats::ASKS_FOR_WRITEUP`], or no doses at all. "No need"
    /// (`writeup_skipped`) still wins, and anything can be written up.
    pub writeup_expected: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExperienceDetail {
    #[serde(flatten)]
    pub experience: Experience,
    pub doses: Vec<Dose>,
    pub timeline: Vec<TimelineEvent>,
}

// ---------- inputs ----------

#[derive(Debug, Deserialize)]
pub struct SubstanceInput {
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub classes: Vec<String>,
    #[serde(default)]
    pub dose_note: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Deserialize)]
pub struct ExperienceInput {
    /// `'session'` (default) or `'note'` — anything else is treated as `'session'`.
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub intention: String,
    #[serde(default)]
    pub setting: String,
    pub started_at: String,
    /// Kept as a sitter (see `Experience::sitting`). Older clients leave it out.
    #[serde(default)]
    pub sitting: bool,
}

fn default_kind() -> String {
    "session".into()
}

#[derive(Debug, Default, Deserialize)]
pub struct DoseInput {
    pub experience_id: i64,
    pub substance_name: String,
    pub amount: Option<f64>,
    #[serde(default = "default_unit")]
    pub unit: String,
    #[serde(default)]
    pub route: String,
    pub taken_at: String,
    #[serde(default)]
    pub note: String,
    #[serde(flatten)]
    pub detail: DoseDetail,
}

fn default_unit() -> String {
    "mg".to_string()
}

#[derive(Debug, Deserialize)]
pub struct TimelineInput {
    pub experience_id: i64,
    pub at: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub mood: String,
    pub intensity: Option<i64>,
}

// ---------- substances ----------

fn json_vec(s: &str) -> Vec<String> {
    serde_json::from_str(s).unwrap_or_default()
}

fn row_to_substance(r: &rusqlite::Row) -> rusqlite::Result<Substance> {
    Ok(Substance {
        id: r.get("id")?,
        name: r.get("name")?,
        aliases: json_vec(&r.get::<_, String>("aliases")?),
        category: r.get("category")?,
        classes: json_vec(&r.get::<_, String>("classes")?),
        dose_note: r.get("dose_note")?,
        notes: r.get("notes")?,
        user_added: r.get::<_, i64>("user_added")? != 0,
        created_at: r.get("created_at")?,
    })
}

pub fn list_substances(conn: &Connection) -> rusqlite::Result<Vec<Substance>> {
    let mut stmt = conn.prepare("SELECT * FROM substances ORDER BY name COLLATE NOCASE")?;
    let rows = stmt.query_map([], row_to_substance)?;
    rows.collect()
}

pub fn add_substance(conn: &Connection, input: &SubstanceInput) -> rusqlite::Result<Substance> {
    // If the user left classes empty, fall back to built-in pharmacology so the
    // safety checker still works for well-known substances.
    let classes = if input.classes.is_empty() {
        crate::interactions::builtin_classes(&input.name)
    } else {
        input.classes.clone()
    };
    let aliases = serde_json::to_string(&input.aliases).unwrap_or_else(|_| "[]".into());
    let classes_json = serde_json::to_string(&classes).unwrap_or_else(|_| "[]".into());

    conn.execute(
        "INSERT INTO substances (name, aliases, category, classes, dose_note, notes, user_added)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1)
         ON CONFLICT(name) DO UPDATE SET
             aliases=excluded.aliases, category=excluded.category, classes=excluded.classes,
             dose_note=excluded.dose_note, notes=excluded.notes",
        params![input.name, aliases, input.category, classes_json, input.dose_note, input.notes],
    )?;
    let mut stmt = conn.prepare("SELECT * FROM substances WHERE name = ?1")?;
    stmt.query_row([&input.name], row_to_substance)
}

fn classes_for(conn: &Connection, name: &str) -> Vec<String> {
    conn.query_row(
        "SELECT classes FROM substances WHERE name = ?1 COLLATE NOCASE",
        [name],
        |r| r.get::<_, String>(0),
    )
    .map(|s| json_vec(&s))
    .ok()
    // Saved with none (the built-in list didn't know it then): ask it again.
    .filter(|c| !c.is_empty())
    .unwrap_or_else(|| crate::interactions::builtin_classes(name))
}

// ---------- experiences ----------

fn row_to_experience(r: &rusqlite::Row) -> rusqlite::Result<Experience> {
    Ok(Experience {
        id: r.get("id")?,
        kind: r.get("kind")?,
        title: r.get("title")?,
        intention: r.get("intention")?,
        setting: r.get("setting")?,
        notes: r.get("notes")?,
        rating: r.get("rating")?,
        started_at: r.get("started_at")?,
        ended_at: r.get("ended_at")?,
        created_at: r.get("created_at")?,
        writeup_skipped: r.get::<_, i64>("writeup_skipped")? != 0,
        sitting: r.get::<_, i64>("sitting")? != 0,
    })
}

pub fn create_experience(conn: &Connection, input: &ExperienceInput) -> rusqlite::Result<Experience> {
    // Normalize, don't validate-and-reject: unknown kinds mean an older client,
    // and an older client means a session (that was the only kind there was).
    let kind = if input.kind == "note" { "note" } else { "session" };
    // A plain note has no doses, so there's nothing to keep apart.
    let sitting = input.sitting && kind == "session";
    conn.execute(
        "INSERT INTO experiences (kind, title, intention, setting, started_at, sitting) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![kind, input.title, input.intention, input.setting, input.started_at, sitting as i64],
    )?;
    let id = conn.last_insert_rowid();
    get_experience_row(conn, id)
}

/// Refuse a session-only operation against a plain note. Notes have no doses, no
/// timeline, and no "end": that invariant is enforced here, not hoped for in the UI.
fn require_session(conn: &Connection, experience_id: i64, what: &str) -> rusqlite::Result<()> {
    let kind: String =
        conn.query_row("SELECT kind FROM experiences WHERE id = ?1", [experience_id], |r| r.get(0))?;
    if kind == "note" {
        // SqliteFailure with a message Displays as just the message, which is what
        // `Db::with`'s to_string() hands the UI.
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT),
            Some(format!("This entry is a plain note, not an experience — it can't have {what}.")),
        ));
    }
    Ok(())
}

fn get_experience_row(conn: &Connection, id: i64) -> rusqlite::Result<Experience> {
    conn.query_row("SELECT * FROM experiences WHERE id = ?1", [id], row_to_experience)
}

pub fn list_experiences(conn: &Connection) -> rusqlite::Result<Vec<ExperienceSummary>> {
    let mut stmt = conn.prepare("SELECT * FROM experiences ORDER BY started_at DESC")?;
    let exps: Vec<Experience> = stmt.query_map([], row_to_experience)?.collect::<Result<_, _>>()?;

    let mut out = Vec::with_capacity(exps.len());
    let mut asks: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    for e in exps {
        let mut s = conn.prepare(
            "SELECT DISTINCT substance_name FROM doses WHERE experience_id = ?1 ORDER BY substance_name",
        )?;
        let substances: Vec<String> =
            s.query_map([e.id], |r| r.get(0))?.collect::<Result<_, _>>()?;
        let dose_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM doses WHERE experience_id = ?1", [e.id], |r| r.get(0))?;
        let writeup_expected = substances.is_empty()
            || substances.iter().any(|n| {
                *asks.entry(n.trim().to_lowercase()).or_insert_with(|| {
                    crate::stats::families_of(conn, n)
                        .iter()
                        .any(|f| crate::stats::ASKS_FOR_WRITEUP.contains(&f.as_str()))
                })
            });
        out.push(ExperienceSummary { experience: e, substances, dose_count, writeup_expected });
    }
    Ok(out)
}

pub fn get_experience(conn: &Connection, id: i64) -> rusqlite::Result<ExperienceDetail> {
    let experience = get_experience_row(conn, id)?;

    let mut ds = conn.prepare("SELECT * FROM doses WHERE experience_id = ?1 ORDER BY taken_at")?;
    let doses: Vec<Dose> = ds
        .query_map([id], dose_from_row)?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|d| profiled(conn, d))
        .collect();

    let mut ts = conn.prepare("SELECT * FROM timeline_events WHERE experience_id = ?1 ORDER BY at")?;
    let timeline: Vec<TimelineEvent> = ts
        .query_map([id], |r| {
            Ok(TimelineEvent {
                id: r.get("id")?,
                experience_id: r.get("experience_id")?,
                at: r.get("at")?,
                note: r.get("note")?,
                mood: r.get("mood")?,
                intensity: r.get("intensity")?,
            })
        })?
        .collect::<Result<_, _>>()?;

    Ok(ExperienceDetail { experience, doses, timeline })
}

pub fn end_experience(conn: &Connection, id: i64, ended_at: &str, rating: Option<i64>, notes: &str) -> rusqlite::Result<Experience> {
    require_session(conn, id, "an end time or rating")?;
    conn.execute(
        "UPDATE experiences SET ended_at = ?2, rating = ?3, notes = ?4 WHERE id = ?1",
        params![id, ended_at, rating, notes],
    )?;
    get_experience_row(conn, id)
}

// ---------- doses & timeline ----------

/// Insert a dose and return it together with any interaction warnings against the
/// other substances already logged in the same experience.
pub fn log_dose(conn: &Connection, input: &DoseInput) -> rusqlite::Result<(Dose, Vec<crate::interactions::Warning>)> {
    require_session(conn, input.experience_id, "doses")?;
    let substance_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM substances WHERE name = ?1 COLLATE NOCASE",
            [&input.substance_name],
            |r| r.get(0),
        )
        .ok();

    conn.execute(
        "INSERT INTO doses (experience_id, substance_id, substance_name, amount, unit, route, taken_at, note,
                            form, per_unit, per_unit_unit, unit_label, estimate, estimate_unit, strain)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            input.experience_id, substance_id, input.substance_name, input.amount,
            input.unit, input.route, input.taken_at, input.note,
            input.detail.form, input.detail.per_unit, input.detail.per_unit_unit,
            input.detail.unit_label, input.detail.estimate, input.detail.estimate_unit,
            input.detail.strain.trim()
        ],
    )?;
    let id = conn.last_insert_rowid();
    let dose = conn.query_row("SELECT * FROM doses WHERE id = ?1", [id], dose_from_row)?;

    name_after_first_dose(conn, input.experience_id, &input.substance_name)?;

    // Every substance in this experience that overlapped another, checked
    // together, then what each dose's amount adds (dose profiles).
    let mut warnings = session_warnings(conn, input.experience_id)?;
    add_profile_context(conn, input.experience_id, &mut warnings)?;
    warnings.extend(daily_limit_warning(conn, &dose)?);
    Ok((profiled(conn, dose), warnings))
}

/// For a substance whose danger is the day's total (acetaminophen, ibuprofen:
/// `field_notes_core::daily`), a warning when this dose brings any 24 hours that
/// hold it near or past the limit. Counts every entry, since a painkiller is as
/// often a routine dose as part of a session; a sitter's report counts only its
/// own doses, and the owner's never count the sat-for person's.
fn daily_limit_warning(conn: &Connection, dose: &Dose) -> rusqlite::Result<Option<crate::interactions::Warning>> {
    use field_notes_core::daily::{daily_warning, has_limit, Timed};
    let Some(info) = pw_lookup(conn, &dose.substance_name)? else { return Ok(None) };
    if !has_limit(&info.name) {
        return Ok(None);
    }
    let Some(new_at) = crate::stats::parse_ts(&dose.taken_at) else { return Ok(None) };
    let minutes = |t: chrono::DateTime<chrono::Utc>| t.timestamp() as f64 / 60.0;
    let sitting: bool =
        conn.query_row("SELECT sitting FROM experiences WHERE id = ?1", [dose.experience_id], |r| r.get(0))?;
    let mut stmt = conn.prepare(
        "SELECT d.substance_name, d.amount, d.unit, d.per_unit, d.per_unit_unit, d.taken_at
         FROM doses d JOIN experiences e ON e.id = d.experience_id
         WHERE CASE WHEN ?2 THEN d.experience_id = ?1 ELSE e.sitting = 0 END",
    )?;
    let rows = stmt.query_map(params![dose.experience_id, sitting], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<f64>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<f64>>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
        ))
    })?;
    // Names resolved once each: "Tylenol" and "acetaminophen" are the same entry.
    let mut same: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    let mut doses = Vec::new();
    for row in rows {
        let (name, amount, unit, per_unit, per_unit_unit, taken_at) = row?;
        let Some(at) = crate::stats::parse_ts(&taken_at) else { continue };
        if (at - new_at).num_hours().abs() > 24 {
            continue;
        }
        let key = name.trim().to_lowercase();
        if !same.contains_key(&key) {
            let is = pw_lookup(conn, &name)?.is_some_and(|i| i.name.eq_ignore_ascii_case(&info.name));
            same.insert(key.clone(), is);
        }
        if !same[&key] {
            continue;
        }
        // Tablets with a strength each count as their weight in all.
        let counted = per_unit.is_some() && !crate::stats::is_mass_unit(&unit);
        let (amount, unit) = if counted { (amount.zip(per_unit).map(|(n, e)| n * e), per_unit_unit) } else { (amount, unit) };
        let mg = amount.and_then(|a| crate::stats::in_unit(a, &unit, "mg")).filter(|_| crate::stats::is_mass_unit(&unit));
        doses.push(Timed { at_min: minutes(at), mg });
    }
    Ok(daily_warning(&info.name, &dose.substance_name, &doses, minutes(new_at)))
}

/// Give an untitled session the name of the first substance logged into it.
///
/// Starting a session mid-stride — especially from the phone, one-handed — is a
/// single tap with nowhere to type a title, and the entry would otherwise land in
/// the journal as "Untitled" forever. The first dose is the most useful thing we
/// know about a session, so it becomes the title.
///
/// Deliberately only the *first* dose: after that the session has a name, and a
/// user who clears the title back to blank meant to, so nothing refills it.
/// Renaming (desktop or phone) overrides this at any point.
fn name_after_first_dose(conn: &Connection, experience_id: i64, substance: &str) -> rusqlite::Result<()> {
    let name = substance.trim();
    if name.is_empty() {
        return Ok(());
    }
    let doses: i64 =
        conn.query_row("SELECT COUNT(*) FROM doses WHERE experience_id = ?1", [experience_id], |r| r.get(0))?;
    if doses != 1 {
        return Ok(());
    }
    conn.execute(
        "UPDATE experiences SET title = ?2 WHERE id = ?1 AND TRIM(COALESCE(title, '')) = ''",
        params![experience_id, name],
    )?;
    Ok(())
}

/// Reference data and classes as this journal knows them: the cached DoseWiki
/// reference, and the person's own catalogue ahead of the built-in classes.
struct DbRef<'a>(&'a Connection);

impl field_notes_core::check::Reference for DbRef<'_> {
    fn lookup(&self, name: &str) -> Option<PwInfo> {
        pw_lookup(self.0, name).ok().flatten()
    }
    fn classes(&self, name: &str) -> Vec<String> {
        classes_for(self.0, name)
    }
}

/// Interaction warnings for one session, counting only pairs that were in the
/// body at the same time (see [`field_notes_core::check::session_warnings`]).
pub fn session_warnings(conn: &Connection, experience_id: i64) -> rusqlite::Result<Vec<crate::interactions::Warning>> {
    let mut stmt = conn.prepare("SELECT substance_name, route, taken_at FROM doses WHERE experience_id = ?1")?;
    let doses: Vec<field_notes_core::check::TimedDose> = stmt
        .query_map([experience_id], |r| {
            let at: String = r.get(2)?;
            Ok(field_notes_core::check::TimedDose {
                name: r.get(0)?,
                route: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                at_min: chrono::DateTime::parse_from_rfc3339(&at).ok().map(|t| t.timestamp() as f64 / 60.0),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(field_notes_core::check::session_warnings(&DbRef(conn), &doses))
}

/// Interaction warnings for doses from anywhere in the journal, timed the same way
/// as one session's (see [`field_notes_core::check::session_warnings`]).
pub fn timed_warnings(conn: &Connection, doses: &[field_notes_core::check::TimedDose]) -> Vec<crate::interactions::Warning> {
    field_notes_core::check::session_warnings(&DbRef(conn), doses)
}

/// Every warning we know about for a set of substances taken together (see
/// [`field_notes_core::check::combo_warnings`]). This is the *only* way warnings
/// should be produced: logging a dose and asking the combo checker must agree.
pub fn combo_warnings(conn: &Connection, names: &[String]) -> Vec<crate::interactions::Warning> {
    field_notes_core::check::combo_warnings(&DbRef(conn), names)
}

pub fn add_timeline_event(conn: &Connection, input: &TimelineInput) -> rusqlite::Result<TimelineEvent> {
    require_session(conn, input.experience_id, "timeline events")?;
    conn.execute(
        "INSERT INTO timeline_events (experience_id, at, note, mood, intensity)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![input.experience_id, input.at, input.note, input.mood, input.intensity],
    )?;
    let id = conn.last_insert_rowid();
    conn.query_row("SELECT * FROM timeline_events WHERE id = ?1", [id], |r| {
        Ok(TimelineEvent {
            id: r.get("id")?,
            experience_id: r.get("experience_id")?,
            at: r.get("at")?,
            note: r.get("note")?,
            mood: r.get("mood")?,
            intensity: r.get("intensity")?,
        })
    })
}

// ---------- by-substance rollup ----------

#[derive(Debug, Clone, Serialize)]
pub struct SubstanceUsage {
    pub substance_name: String,
    pub times_used: i64,
    pub doses: Vec<Dose>,
}

/// Every dose grouped by substance, most-used first — "organize by substance and
/// dosage."
pub fn usage_by_substance(conn: &Connection) -> rusqlite::Result<Vec<SubstanceUsage>> {
    let mut stmt = conn.prepare(
        "SELECT substance_name, COUNT(*) c FROM doses
         WHERE experience_id NOT IN (SELECT id FROM experiences WHERE sitting = 1)
         GROUP BY substance_name COLLATE NOCASE ORDER BY c DESC, substance_name",
    )?;
    let heads: Vec<(String, i64)> =
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;

    let mut out = Vec::with_capacity(heads.len());
    for (name, times) in heads {
        let mut ds = conn.prepare(
            "SELECT * FROM doses WHERE substance_name = ?1 COLLATE NOCASE
               AND experience_id NOT IN (SELECT id FROM experiences WHERE sitting = 1)
             ORDER BY taken_at DESC",
        )?;
        let doses: Vec<Dose> = ds
            .query_map([&name], dose_from_row)?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(|d| profiled(conn, d))
            .collect();
        out.push(SubstanceUsage { substance_name: name, times_used: times, doses });
    }
    Ok(out)
}

// ---------- edit & delete ----------

#[derive(Debug, Deserialize)]
pub struct ExperienceUpdate {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub intention: String,
    #[serde(default)]
    pub setting: String,
    #[serde(default)]
    pub notes: String,
    pub rating: Option<i64>,
    pub started_at: String,
    pub ended_at: Option<String>,
    /// Kept as a sitter or not; left out (an older phone or laptop), it stays as it was.
    #[serde(default)]
    pub sitting: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct DoseUpdate {
    pub substance_name: String,
    pub amount: Option<f64>,
    #[serde(default = "default_unit")]
    pub unit: String,
    #[serde(default)]
    pub route: String,
    pub taken_at: String,
    #[serde(default)]
    pub note: String,
    /// The whole detail as the form now shows it, under `"detail"`. Unlike a new
    /// dose, where it's plain fields, an edit nests it: an edit from an older
    /// phone or laptop has no `detail`, and then the dose keeps what it had
    /// rather than losing it.
    #[serde(default)]
    pub detail: Option<DoseDetail>,
}

/// Mark an entry as not needing a write-up, or undo that.
pub fn set_writeup_skipped(conn: &Connection, id: i64, skipped: bool) -> rusqlite::Result<Experience> {
    conn.execute("UPDATE experiences SET writeup_skipped = ?2 WHERE id = ?1", params![id, skipped as i64])?;
    get_experience_row(conn, id)
}

pub fn update_experience(conn: &Connection, id: i64, u: &ExperienceUpdate) -> rusqlite::Result<Experience> {
    conn.execute(
        "UPDATE experiences SET title=?2, intention=?3, setting=?4, notes=?5, rating=?6,
             started_at=?7, ended_at=?8 WHERE id=?1",
        params![id, u.title, u.intention, u.setting, u.notes, u.rating, u.started_at, u.ended_at],
    )?;
    if let Some(sitting) = u.sitting {
        conn.execute(
            "UPDATE experiences SET sitting = ?2 WHERE id = ?1 AND kind = 'session'",
            params![id, sitting as i64],
        )?;
    }
    get_experience_row(conn, id)
}

#[derive(Debug, Deserialize)]
pub struct TimelineUpdate {
    pub at: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub mood: String,
    pub intensity: Option<i64>,
}

pub fn update_timeline_event(conn: &Connection, id: i64, u: &TimelineUpdate) -> rusqlite::Result<TimelineEvent> {
    conn.execute(
        "UPDATE timeline_events SET at=?2, note=?3, mood=?4, intensity=?5 WHERE id=?1",
        params![id, u.at, u.note, u.mood, u.intensity],
    )?;
    conn.query_row("SELECT * FROM timeline_events WHERE id = ?1", [id], |r| {
        Ok(TimelineEvent {
            id: r.get("id")?,
            experience_id: r.get("experience_id")?,
            at: r.get("at")?,
            note: r.get("note")?,
            mood: r.get("mood")?,
            intensity: r.get("intensity")?,
        })
    })
}

/// One dose by its id.
pub fn get_dose(conn: &Connection, id: i64) -> rusqlite::Result<Dose> {
    conn.query_row("SELECT * FROM doses WHERE id = ?1", [id], dose_from_row)
}

pub fn update_dose(conn: &Connection, id: i64, u: &DoseUpdate) -> rusqlite::Result<Dose> {
    let substance_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM substances WHERE name = ?1 COLLATE NOCASE",
            [&u.substance_name],
            |r| r.get(0),
        )
        .ok();
    conn.execute(
        "UPDATE doses SET substance_id=?2, substance_name=?3, amount=?4, unit=?5, route=?6,
             taken_at=?7, note=?8 WHERE id=?1",
        params![id, substance_id, u.substance_name, u.amount, u.unit, u.route, u.taken_at, u.note],
    )?;
    if let Some(d) = &u.detail {
        conn.execute(
            "UPDATE doses SET form=?2, per_unit=?3, per_unit_unit=?4, unit_label=?5, estimate=?6,
                 estimate_unit=?7, strain=?8 WHERE id=?1",
            params![id, d.form, d.per_unit, d.per_unit_unit, d.unit_label, d.estimate, d.estimate_unit, d.strain.trim()],
        )?;
    }
    Ok(profiled(conn, conn.query_row("SELECT * FROM doses WHERE id = ?1", [id], dose_from_row)?))
}

pub fn delete_experience(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM experiences WHERE id = ?1", [id])?;
    Ok(())
}

pub fn delete_dose(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM doses WHERE id = ?1", [id])?;
    Ok(())
}

// ---------- journal settings ----------

pub fn get_setting(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT value FROM journal_settings WHERE key = ?1", [key], |r| r.get(0)).optional()
}

/// Set `key`, or clear it with `None`.
pub fn set_setting(conn: &Connection, key: &str, value: Option<&str>) -> rusqlite::Result<()> {
    match value {
        Some(v) => conn.execute(
            "INSERT INTO journal_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, v],
        )?,
        None => conn.execute("DELETE FROM journal_settings WHERE key = ?1", [key])?,
    };
    Ok(())
}

// ---------- sleep ----------

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SleepNight {
    /// The local date of the evening.
    pub night: String,
    /// 1 (badly) to 5 (well).
    pub rating: i64,
}

/// Is the morning question on? Off unless the person turned it on.
pub fn sleep_checkin_on(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(get_setting(conn, "sleep_checkin")?.as_deref() == Some("on"))
}

pub fn sleep_rating(conn: &Connection, night: &str) -> rusqlite::Result<Option<i64>> {
    conn.query_row("SELECT rating FROM sleep_log WHERE night = ?1", [night], |r| r.get(0)).optional()
}

/// Rate a night, or take the rating back with `None`.
pub fn log_sleep(conn: &Connection, night: &str, rating: Option<i64>) -> rusqlite::Result<()> {
    match rating {
        Some(r) => conn.execute(
            "INSERT INTO sleep_log (night, rating) VALUES (?1, ?2)
             ON CONFLICT (night) DO UPDATE SET rating = excluded.rating, logged_at = datetime('now')",
            params![night, r],
        )?,
        None => conn.execute("DELETE FROM sleep_log WHERE night = ?1", [night])?,
    };
    Ok(())
}

/// Every rated night, oldest first.
pub fn sleep_nights(conn: &Connection) -> rusqlite::Result<Vec<SleepNight>> {
    let mut stmt = conn.prepare("SELECT night, rating FROM sleep_log ORDER BY night")?;
    let nights = stmt.query_map([], |r| Ok(SleepNight { night: r.get(0)?, rating: r.get(1)? }))?.collect();
    nights
}

// ---------- capsule kinds ----------

/// The key a substance's own settings are stored under (capsule kinds, how it's
/// taken): the substance the name means, so "shrooms" and "Psilocybin
/// Mushrooms" share them.
pub(crate) fn substance_key(conn: &Connection, substance: &str) -> rusqlite::Result<String> {
    let s = substance.trim();
    Ok(name_index(conn)?.canonical(s).unwrap_or_else(|| s.to_string()).to_lowercase())
}

/// The strains already logged for a substance ("shrooms" and "Psilocybin
/// Mushrooms" share them), most recently used first, each spelling once.
pub fn list_strains(conn: &Connection, substance: &str) -> rusqlite::Result<Vec<String>> {
    let names = name_index(conn)?;
    let key_of = |s: &str| {
        let s = s.trim();
        names.canonical(s).unwrap_or_else(|| s.to_string()).to_lowercase()
    };
    let key = key_of(substance);
    let mut stmt = conn.prepare(
        "SELECT substance_name, strain FROM doses WHERE strain <> '' ORDER BY taken_at DESC, id DESC",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out: Vec<String> = Vec::new();
    for row in rows {
        let (name, strain) = row?;
        let strain = strain.trim().to_string();
        if key_of(&name) == key && !strain.is_empty() && !out.iter().any(|s| s.eq_ignore_ascii_case(&strain)) {
            out.push(strain);
        }
    }
    Ok(out)
}

pub fn list_unit_kinds(conn: &Connection, substance: &str) -> rusqlite::Result<Vec<UnitKind>> {
    let key = substance_key(conn, substance)?;
    let mut stmt = conn.prepare(
        "SELECT id, substance, label, per_unit, per_unit_unit FROM unit_kinds
         WHERE substance = ?1 ORDER BY label COLLATE NOCASE",
    )?;
    let kinds = stmt
        .query_map([key], |r| {
            Ok(UnitKind {
                id: r.get(0)?,
                substance: r.get(1)?,
                label: r.get(2)?,
                per_unit: r.get(3)?,
                per_unit_unit: r.get(4)?,
            })
        })?
        .collect();
    kinds
}

/// Add a kind, or change the amount of the one with this label.
pub fn save_unit_kind(conn: &Connection, substance: &str, k: &UnitKind) -> rusqlite::Result<UnitKind> {
    let key = substance_key(conn, substance)?;
    let label = k.label.trim();
    conn.execute(
        "INSERT INTO unit_kinds (substance, label, per_unit, per_unit_unit) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (substance, label) DO UPDATE SET per_unit = excluded.per_unit,
             per_unit_unit = excluded.per_unit_unit",
        params![key, label, k.per_unit, k.per_unit_unit.trim()],
    )?;
    conn.query_row(
        "SELECT id, substance, label, per_unit, per_unit_unit FROM unit_kinds WHERE substance = ?1 AND label = ?2",
        params![key, label],
        |r| {
            Ok(UnitKind {
                id: r.get(0)?,
                substance: r.get(1)?,
                label: r.get(2)?,
                per_unit: r.get(3)?,
                per_unit_unit: r.get(4)?,
            })
        },
    )
}

pub fn delete_unit_kind(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM unit_kinds WHERE id = ?1", [id])?;
    Ok(())
}

pub fn delete_timeline_event(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM timeline_events WHERE id = ?1", [id])?;
    Ok(())
}

pub fn delete_substance(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM substances WHERE id = ?1", [id])?;
    Ok(())
}

// ---------- duplicates ----------

/// What makes two entries "the same entry": everything the user wrote — kind,
/// title, intention, setting, write-up, rating, times, every dose and timeline
/// note — and nothing the database assigned (IDs, `created_at`). Takes the JSON
/// shape of an [`ExperienceDetail`], so an entry here and one on a server (which
/// arrives as JSON) compare the same way.
///
/// Deliberately strict: a copy that differs in any word is *not* a duplicate. Only
/// the formatting noise that a round trip between computers can introduce is
/// ignored — surrounding whitespace, `\r\n`, `T` vs space and a trailing `Z` or
/// fractional seconds in timestamps, and the order doses and notes come back in.
pub fn fingerprint(d: &serde_json::Value) -> String {
    fn text(v: &serde_json::Value) -> String {
        match v {
            serde_json::Value::Null => String::new(),
            serde_json::Value::String(s) => s.replace("\r\n", "\n").trim().to_string(),
            serde_json::Value::Number(n) => n.as_f64().map(|f| format!("{f}")).unwrap_or_default(),
            other => other.to_string(),
        }
    }
    fn time(v: &serde_json::Value) -> String {
        let t = text(v).replace('T', " ");
        let t = t.trim_end_matches('Z');
        t.split('.').next().unwrap_or(t).to_string()
    }
    let rows = |key: &str, row: &dyn Fn(&serde_json::Value) -> String| -> Vec<String> {
        let mut v: Vec<String> = d[key].as_array().map(|a| a.iter().map(row).collect()).unwrap_or_default();
        v.sort();
        v
    };
    let doses = rows("doses", &|x| {
        let mut f = vec![time(&x["taken_at"]), text(&x["substance_name"]).to_lowercase(), text(&x["amount"]),
                         text(&x["unit"]), text(&x["route"]), text(&x["note"])];
        // Only when said, so a dose without them (every dose before v0.24, and
        // every dose from an older server) fingerprints exactly as it always has.
        let detail: Vec<String> = ["form", "per_unit", "per_unit_unit", "unit_label", "estimate", "estimate_unit"]
            .iter()
            .map(|k| text(&x[*k]))
            .collect();
        if detail.iter().any(|v| !v.is_empty()) {
            f.extend(detail);
        }
        // The same for a strain (v0.40): a dose without one fingerprints as before.
        let strain = text(&x["strain"]);
        if !strain.is_empty() {
            f.push(format!("strain={strain}"));
        }
        f.join("\u{1f}")
    });
    let timeline = rows("timeline", &|x| {
        [time(&x["at"]), text(&x["note"]), text(&x["mood"]), text(&x["intensity"])].join("\u{1f}")
    });
    serde_json::json!([
        text(&d["kind"]), text(&d["title"]), text(&d["intention"]), text(&d["setting"]),
        text(&d["notes"]), text(&d["rating"]), time(&d["started_at"]), time(&d["ended_at"]),
        doses, timeline,
    ])
    .to_string()
}

/// Remove entries that are exact copies of another entry (see [`fingerprint`]),
/// keeping the oldest of each set. Returns how many were removed. Safe to run at
/// any time: an entry with anything of its own — one more dose, one changed word —
/// is never touched.
pub fn remove_duplicate_experiences(conn: &Connection) -> rusqlite::Result<usize> {
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM experiences ORDER BY id")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut seen = std::collections::HashSet::new();
    let mut extra = Vec::new();
    for id in ids {
        let detail = get_experience(conn, id)?;
        let v = serde_json::to_value(&detail).unwrap_or_default();
        if !seen.insert(fingerprint(&v)) {
            extra.push(id);
        }
    }
    for id in &extra {
        delete_experience(conn, *id)?;
    }
    Ok(extra.len())
}

// ---------- DoseWiki reference cache ----------

/// Replace the whole cache with a freshly loaded set, in one transaction.
pub fn pw_replace_all(conn: &mut Connection, subs: &[PwInfo]) -> rusqlite::Result<usize> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM pw_substances", [])?;
    {
        let mut stmt = tx.prepare("INSERT OR REPLACE INTO pw_substances (name, data) VALUES (?1, ?2)")?;
        for s in subs {
            let data = serde_json::to_string(s).unwrap_or_default();
            stmt.execute(params![s.name, data])?;
        }
    }
    tx.commit()?;
    Ok(subs.len())
}

/// Look up cached reference data by substance name, falling back to an alias
/// match against the stored common names, then to the name the spelling means
/// ([`name_index`]: "3meopcp" is 3-MeO-PCP), so an entry logged that way gets the
/// same combination check and timing that Stats already counts it under.
pub fn pw_lookup(conn: &Connection, name: &str) -> rusqlite::Result<Option<PwInfo>> {
    let reference = pw_lookup_reference(conn, name)?;
    // The person's own figures, saved under the name they logged or the
    // reference's name for it.
    let mine = match my_ref(conn, name)? {
        Some(r) => Some(r),
        None => match &reference {
            Some(i) if !i.name.eq_ignore_ascii_case(name.trim()) => my_ref(conn, &i.name)?,
            _ => None,
        },
    };
    Ok(with_my_figures(reference, mine, name))
}

fn pw_lookup_reference(conn: &Connection, name: &str) -> rusqlite::Result<Option<PwInfo>> {
    if let Some(info) = pw_lookup_as_written(conn, name)? {
        return Ok(Some(info));
    }
    match name_index(conn)?.canonical(name) {
        Some(meant) if !meant.eq_ignore_ascii_case(name.trim()) => pw_lookup_as_written(conn, &meant),
        _ => Ok(None),
    }
}

const MY_TIMINGS: &str = "Timings you entered yourself.";
const SOME_MY_TIMINGS: &str = "Some timings here are ones you entered yourself.";

/// How long something lasts, as the person entered it: one route's stages, in the
/// reference's own words ("30–60 minutes", "2 hours").
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MyTimings {
    pub route: String,
    pub onset: Option<String>,
    pub come_up: Option<String>,
    pub peak: Option<String>,
    pub offset: Option<String>,
    pub after_effects: Option<String>,
    pub total: Option<String>,
}

/// The person's timings saved for `name`, as they entered them.
pub fn my_ref(conn: &Connection, name: &str) -> rusqlite::Result<Option<MyTimings>> {
    let data: Option<String> = conn
        .query_row("SELECT data FROM my_refs WHERE name = ?1", [name.trim()], |r| r.get(0))
        .optional()?;
    Ok(data.and_then(|d| serde_json::from_str(&d).ok()))
}

pub fn set_my_ref(conn: &Connection, name: &str, t: &MyTimings) -> rusqlite::Result<()> {
    let data = serde_json::to_string(t).expect("timings serialise");
    conn.execute(
        "INSERT INTO my_refs (name, data) VALUES (?1, ?2)
         ON CONFLICT(name) DO UPDATE SET data = excluded.data, updated_at = datetime('now')",
        params![name.trim(), data],
    )?;
    Ok(())
}

pub fn delete_my_ref(conn: &Connection, name: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM my_refs WHERE name = ?1", [name.trim()])?;
    Ok(())
}

/// A route with only timings: no dose figures, so nothing is ever placed on tiers
/// the person didn't get from the reference.
fn timings_roa(t: &MyTimings) -> crate::pw::PwRoa {
    crate::pw::PwRoa {
        name: t.route.clone(),
        units: None,
        threshold: None,
        light: Default::default(),
        common: Default::default(),
        strong: Default::default(),
        heavy: None,
        heavy_max: None,
        onset: t.onset.clone(),
        come_up: t.come_up.clone(),
        peak: t.peak.clone(),
        offset: t.offset.clone(),
        after_effects: t.after_effects.clone(),
        total: t.total.clone(),
        half_life: None,
    }
}

/// The reference entry with the person's timings filling its gaps: a route it
/// lacks is added (timings only), and on a route it has, only empty stages are
/// filled. The reference's own timings always win. With no reference entry, the
/// person's timings stand alone.
fn with_my_figures(reference: Option<PwInfo>, mine: Option<MyTimings>, name: &str) -> Option<PwInfo> {
    let Some(mine) = mine else { return reference };
    let Some(mut info) = reference else {
        return Some(PwInfo {
            name: name.trim().to_string(),
            common_names: vec![],
            psychoactive: vec![],
            chemical: vec![],
            roas: vec![timings_roa(&mine)],
            interactions: vec![],
            dose_note: Some(MY_TIMINGS.into()),
            mine: true,
        });
    };
    let mut used = false;
    let route = crate::pw::route_key(&mine.route);
    match info.roas.iter_mut().find(|r| crate::pw::route_key(&r.name) == route) {
        Some(r) => {
            let mut fill = |slot: &mut Option<String>, from: &Option<String>| {
                if slot.is_none() && from.is_some() {
                    *slot = from.clone();
                    used = true;
                }
            };
            fill(&mut r.onset, &mine.onset);
            fill(&mut r.come_up, &mine.come_up);
            fill(&mut r.peak, &mine.peak);
            fill(&mut r.offset, &mine.offset);
            fill(&mut r.after_effects, &mine.after_effects);
            fill(&mut r.total, &mine.total);
        }
        None => {
            info.roas.push(timings_roa(&mine));
            used = true;
        }
    }
    if used {
        info.mine = true;
        info.dose_note = Some(match info.dose_note.take() {
            Some(n) => format!("{n} {SOME_MY_TIMINGS}"),
            None => SOME_MY_TIMINGS.into(),
        });
    }
    Some(info)
}

fn pw_lookup_as_written(conn: &Connection, name: &str) -> rusqlite::Result<Option<PwInfo>> {
    let exact: Option<String> = conn
        .query_row("SELECT data FROM pw_substances WHERE name = ?1 COLLATE NOCASE", [name], |r| r.get(0))
        .optional()?;
    if let Some(d) = exact {
        return Ok(serde_json::from_str(&d).ok());
    }
    // One of an entry's other names. The LIKE only narrows the search: an entry's
    // data also holds its interaction lists, so "Acetaminophen" is in
    // Armodafinil's (as something not to mix with it) without being its name.
    let mut stmt = conn.prepare("SELECT data FROM pw_substances WHERE data LIKE ?1 COLLATE NOCASE")?;
    let rows = stmt.query_map([format!("%\"{name}\"%")], |r| r.get::<_, String>(0))?;
    for data in rows {
        if let Ok(info) = serde_json::from_str::<PwInfo>(&data?) {
            if info.common_names.iter().any(|c| c.trim().eq_ignore_ascii_case(name.trim())) {
                return Ok(Some(info));
            }
        }
    }
    Ok(None)
}

/// Every substance in the dose reference with its street names — so a pasted log
/// that says "mesc" or "molly" can be matched to a real entry. Reference data only.
pub fn pw_names(conn: &Connection) -> rusqlite::Result<Vec<PwName>> {
    let mut stmt = conn.prepare("SELECT data FROM pw_substances ORDER BY name")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut out = Vec::new();
    for data in rows {
        if let Ok(info) = serde_json::from_str::<PwInfo>(&data?) {
            out.push(PwName { name: info.name, aliases: info.common_names });
        }
    }
    Ok(out)
}

/// Which substance typed names mean (`field_notes_core::names`): the person's own
/// catalogue first, then the dose reference's names and street names.
pub fn name_index(conn: &Connection) -> rusqlite::Result<field_notes_core::names::NameIndex> {
    let own: Vec<(String, Vec<String>)> = list_substances(conn)?.into_iter().map(|s| (s.name, s.aliases)).collect();
    let reference: Vec<(String, Vec<String>)> = pw_names(conn)?.into_iter().map(|n| (n.name, n.aliases)).collect();
    Ok(field_notes_core::names::NameIndex::new(&own, &reference))
}

#[derive(Debug, Serialize)]
pub struct PwName {
    pub name: String,
    pub aliases: Vec<String>,
}

/// (number of cached substances, most recent fetch timestamp).
pub fn pw_status(conn: &Connection) -> rusqlite::Result<(i64, Option<String>)> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM pw_substances", [], |r| r.get(0))?;
    let last: Option<String> = conn.query_row("SELECT MAX(fetched_at) FROM pw_substances", [], |r| r.get(0))?;
    Ok((count, last))
}

/// Graded warnings from DoseWiki's interaction lists for every pair of the given
/// substances that has cached reference data.
pub fn pw_interaction_warnings(conn: &Connection, names: &[String]) -> Vec<crate::interactions::Warning> {
    field_notes_core::check::pw_interaction_warnings(&DbRef(conn), names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use field_notes_core::check::{family_match, matches_interaction};

    fn info(name: &str, common: &[&str], psy: &[&str], chem: &[&str]) -> PwInfo {
        let v = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect();
        PwInfo {
            name: name.into(),
            common_names: v(common),
            psychoactive: v(psy),
            chemical: v(chem),
            roas: vec![],
            interactions: vec![],
            dose_note: None,
            mine: false,
        }
    }

    #[test]
    fn a_one_letter_street_name_does_not_match_inside_another_word() {
        // LSD is also "L", MDMA "E" and "X", ketamine "K". Each of these was a
        // false "dangerous combination" before matching went whole-word.
        let lsd = info("LSD", &["Acid", "L", "LSD-25"], &["Psychedelic"], &["Lysergamide"]);
        let mdma = info("MDMA", &["Molly", "E", "X", "MD"], &["Entactogen", "Stimulant"], &["Amphetamine"]);
        let ket = info("Ketamine", &["K", "Ket"], &["Dissociative"], &["Arylcyclohexylamine"]);
        for i in ["Lithium", "Tramadol", "Alcohol"] {
            assert!(!matches_interaction(i, &lsd), "{i} must not match LSD");
        }
        assert!(!matches_interaction("Diphenhydramine", &mdma));
        assert!(!matches_interaction("Psychedelics", &info("Heroin", &["H", "Smack"], &["Opioid"], &["Morphinan"])));
        assert!(!matches_interaction("Tricyclic antidepressants", &info("Alprazolam", &[], &["Depressant"], &["Benzodiazepine"])));
        assert!(!matches_interaction("Ketamine", &info("Clonazepam", &["K-pin"], &["Depressant"], &["Benzodiazepine"])));
        assert!(matches_interaction("Ketamine", &ket));
    }

    #[test]
    fn real_matches_still_match() {
        let mdma = info("MDMA", &["Molly", "E"], &["Entactogen", "Stimulant"], &["Amphetamine"]);
        assert!(matches_interaction("MDMA", &mdma));
        assert!(matches_interaction("Molly", &mdma));
        assert!(matches_interaction("Amphetamines", &mdma));
        assert!(matches_interaction("Stimulants", &mdma));
        let ghb = info("GHB", &["G"], &["Depressant"], &[]);
        assert!(matches_interaction("GHB/GBL", &ghb));
        // A class written with a qualifier, which plain substring matching missed.
        let fa = info("2-FA", &[], &["Stimulant"], &["Amphetamine (substituted)"]);
        assert!(matches_interaction("Amphetamines", &fa));
        let mild = info("3-MeO-PCPr", &[], &["Dissociative", "Stimulant (mild)"], &[]);
        assert!(matches_interaction("Stimulants", &mild));
        let dmt = info("DMT", &[], &["Psychedelic"], &["Tryptamine"]);
        assert!(matches_interaction("Tryptamines", &dmt));
    }

    #[test]
    fn a_warning_about_tramadol_reaches_its_active_metabolite() {
        let odsmt = info("O-Desmethyltramadol", &[], &[], &["Phenylpropylamine"]);
        assert!(matches_interaction("Tramadol", &odsmt));
        // One direction only: the metabolite is not tramadol for every other purpose.
        let tramadol = info("Tramadol", &["Ultram"], &["Opioid"], &[]);
        assert!(!matches_interaction("O-Desmethyltramadol", &tramadol));
    }

    #[test]
    fn mdma_and_o_desmethyltramadol_are_flagged_from_the_bundled_reference() {
        let c = mem();
        let mut c = c;
        let all = crate::pw::parse_slim(include_str!("../resources/dosewiki.json")).unwrap();
        pw_replace_all(&mut c, &all).unwrap();
        let w = pw_interaction_warnings(&c, &["MDMA".into(), "O-Desmethyltramadol".into()]);
        assert!(w.iter().any(|x| x.severity == "danger"), "{w:?}");
    }

    fn mem() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        c.execute_batch(SCHEMA).unwrap();
        c
    }

    fn my_timings(route: &str) -> MyTimings {
        MyTimings {
            route: route.into(),
            onset: Some("30–60 minutes".into()),
            peak: Some("1–2 hours".into()),
            total: Some("6–8 hours".into()),
            ..Default::default()
        }
    }

    #[test]
    fn your_own_timings_stand_in_where_the_reference_has_nothing() {
        let c = mem();
        assert!(pw_lookup(&c, "Nurtec").unwrap().is_none());
        set_my_ref(&c, "Nurtec", &my_timings("oral")).unwrap();
        let info = pw_lookup(&c, "nurtec").unwrap().expect("found by any case");
        assert!(info.mine);
        assert_eq!(info.roas[0].total.as_deref(), Some("6–8 hours"));
        assert_eq!(info.roas[0].common.min, None, "timings only, never dose figures");
        assert_eq!(info.dose_note.as_deref(), Some(MY_TIMINGS));
        // Saving again replaces; deleting removes.
        let mut changed = my_timings("oral");
        changed.total = Some("12 hours".into());
        set_my_ref(&c, "NURTEC", &changed).unwrap();
        assert_eq!(my_ref(&c, "Nurtec").unwrap().unwrap().total.as_deref(), Some("12 hours"));
        delete_my_ref(&c, "Nurtec").unwrap();
        assert!(pw_lookup(&c, "Nurtec").unwrap().is_none());
    }

    #[test]
    fn your_own_timings_fill_only_what_the_reference_leaves_empty() {
        let mut c = mem();
        let mut reference = info("Caffeine", &[], &[], &[]);
        let mut oral = timings_roa(&MyTimings { route: "oral".into(), total: Some("3–5 hours".into()), ..Default::default() });
        oral.units = Some("mg".into());
        oral.common = crate::pw::Range { min: Some(75.0), max: Some(250.0) };
        reference.roas = vec![oral];
        pw_replace_all(&mut c, &[reference]).unwrap();

        let mut mine = my_timings("Oral");
        mine.total = Some("10 hours".into());
        set_my_ref(&c, "Caffeine", &mine).unwrap();
        let got = pw_lookup(&c, "Caffeine").unwrap().unwrap();
        let r = &got.roas[0];
        assert_eq!(r.total.as_deref(), Some("3–5 hours"), "the reference wins");
        assert_eq!(r.common.min, Some(75.0), "dose figures untouched");
        assert_eq!(r.onset.as_deref(), Some("30–60 minutes"), "a gap is filled");
        assert!(got.mine);
        assert_eq!(got.dose_note.as_deref(), Some(SOME_MY_TIMINGS));

        // A route the reference lacks is added, with timings only.
        set_my_ref(&c, "Caffeine", &my_timings("sublingual")).unwrap();
        let got = pw_lookup(&c, "Caffeine").unwrap().unwrap();
        assert_eq!(got.roas.len(), 2);
        assert_eq!(got.roas[0].onset, None, "oral is the reference's alone again");
        assert_eq!(got.roas[1].common.min, None);
    }

    #[test]
    fn your_own_im_timings_fill_the_references_im_route_however_its_spelled() {
        // Ketamine's DoseWiki entry calls it "I.M."; the dose form says "IM".
        let mut c = mem();
        let mut reference = info("Ketamine", &[], &[], &[]);
        let im = timings_roa(&MyTimings { route: "I.M.".into(), total: Some("1–2 hours".into()), ..Default::default() });
        reference.roas = vec![im];
        pw_replace_all(&mut c, &[reference]).unwrap();

        let mine = MyTimings { route: "im".into(), come_up: Some("5 minutes".into()), offset: Some("1 hour".into()), ..Default::default() };
        set_my_ref(&c, "Ketamine", &mine).unwrap();
        let got = pw_lookup(&c, "Ketamine").unwrap().unwrap();
        assert_eq!(got.roas.len(), 1, "no second IM route");
        assert_eq!(got.roas[0].come_up.as_deref(), Some("5 minutes"));
        assert_eq!(got.roas[0].total.as_deref(), Some("1–2 hours"));
        assert!(got.mine);
    }

    #[test]
    fn full_round_trip_with_interaction_warning() {
        let c = mem();

        // Catalogue two substances that should flag against each other.
        add_substance(&c, &SubstanceInput {
            name: "MDMA".into(), aliases: vec![], category: "empathogen".into(),
            classes: vec![], dose_note: String::new(), notes: String::new(),
        }).unwrap();
        add_substance(&c, &SubstanceInput {
            name: "sertraline".into(), aliases: vec![], category: "SSRI".into(),
            classes: vec!["ssri".into()], dose_note: String::new(), notes: String::new(),
        }).unwrap();

        let exp = create_experience(&c, &ExperienceInput {
            kind: "session".into(),
            title: "test".into(), intention: String::new(), setting: String::new(),
            started_at: "2026-01-01T20:00:00Z".into(),
            sitting: false,
        }).unwrap();

        let (_d1, w1) = log_dose(&c, &DoseInput {
            experience_id: exp.id, substance_name: "MDMA".into(), amount: Some(100.0),
            unit: "mg".into(), route: "oral".into(), taken_at: "2026-01-01T20:05:00Z".into(),
            note: String::new(),
            ..Default::default()
        }).unwrap();
        assert!(w1.is_empty(), "single substance should not warn");

        let (_d2, w2) = log_dose(&c, &DoseInput {
            experience_id: exp.id, substance_name: "sertraline".into(), amount: Some(50.0),
            unit: "mg".into(), route: "oral".into(), taken_at: "2026-01-01T21:00:00Z".into(),
            note: String::new(),
            ..Default::default()
        }).unwrap();
        assert!(!w2.is_empty(), "MDMA + SSRI must produce a warning");

        // list + rollup
        let list = list_experiences(&c).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].dose_count, 2);
        assert_eq!(list[0].substances.len(), 2);

        let usage = usage_by_substance(&c).unwrap();
        assert_eq!(usage.len(), 2);
        assert!(usage.iter().all(|u| u.times_used == 1));

        let detail = get_experience(&c, exp.id).unwrap();
        assert_eq!(detail.doses.len(), 2);
    }

    #[test]
    fn an_untitled_session_takes_the_name_of_its_first_dose() {
        let c = mem();
        let blank = |started_at: &str, title: &str| {
            create_experience(&c, &ExperienceInput {
                kind: "session".into(), title: title.into(),
                intention: String::new(), setting: String::new(),
                started_at: started_at.into(),
                sitting: false,
            }).unwrap()
        };
        let dose = |exp: i64, name: &str, at: &str| {
            log_dose(&c, &DoseInput {
                experience_id: exp, substance_name: name.into(), amount: Some(100.0),
                unit: "mg".into(), route: "oral".into(), taken_at: at.into(),
                note: String::new(),
                ..Default::default()
            }).unwrap()
        };

        // Started from the phone with nowhere to type a title: the first dose names it.
        let auto = blank("2026-08-01T20:00:00Z", "");
        assert_eq!(auto.title, "");
        dose(auto.id, "ketamine", "2026-08-01T20:10:00Z");
        assert_eq!(get_experience_row(&c, auto.id).unwrap().title, "ketamine");

        // The second dose does not rename it — only the first one names a session.
        dose(auto.id, "MDMA", "2026-08-01T21:00:00Z");
        assert_eq!(get_experience_row(&c, auto.id).unwrap().title, "ketamine");

        // …and a title the user typed is never overwritten.
        let named = blank("2026-08-02T20:00:00Z", "Birthday");
        dose(named.id, "LSD", "2026-08-02T20:10:00Z");
        assert_eq!(get_experience_row(&c, named.id).unwrap().title, "Birthday");

        // A cleared title stays cleared: that was a decision, not a gap to fill.
        update_experience(&c, auto.id, &ExperienceUpdate {
            title: String::new(), intention: String::new(), setting: String::new(),
            notes: String::new(), rating: None,
            started_at: "2026-08-01T20:00:00Z".into(), ended_at: None,
            sitting: None,
        }).unwrap();
        dose(auto.id, "caffeine", "2026-08-01T22:00:00Z");
        assert_eq!(get_experience_row(&c, auto.id).unwrap().title, "");
    }

    #[test]
    fn timeline_events_can_be_edited_in_place() {
        let c = mem();
        let exp = create_experience(&c, &ExperienceInput {
            kind: "session".into(),
            title: "test".into(), intention: String::new(), setting: String::new(),
            started_at: "2026-01-01T20:00:00Z".into(),
            sitting: false,
        }).unwrap();
        let ev = add_timeline_event(&c, &TimelineInput {
            experience_id: exp.id, at: "2026-01-01T21:00:00Z".into(),
            note: "coming up".into(), mood: "nervous".into(), intensity: Some(3),
        }).unwrap();

        let edited = update_timeline_event(&c, ev.id, &TimelineUpdate {
            at: "2026-01-01T21:10:00Z".into(),
            note: "coming up smoothly".into(), mood: "settled".into(), intensity: Some(4),
        }).unwrap();
        assert_eq!(edited.id, ev.id);
        assert_eq!(edited.experience_id, exp.id, "editing never moves an event to another experience");
        assert_eq!(edited.at, "2026-01-01T21:10:00Z");
        assert_eq!(edited.note, "coming up smoothly");
        assert_eq!(edited.mood, "settled");
        assert_eq!(edited.intensity, Some(4));

        // It's the stored row, not an echo.
        let detail = get_experience(&c, exp.id).unwrap();
        assert_eq!(detail.timeline.len(), 1);
        assert_eq!(detail.timeline[0].note, "coming up smoothly");
    }

    #[test]
    fn plain_notes_are_explicit_and_session_only_ops_refuse_them() {
        let c = mem();

        // Kind is normalized at creation: unknown values mean an older client.
        let weird = create_experience(&c, &ExperienceInput {
            kind: "diary".into(), title: "old client".into(),
            intention: String::new(), setting: String::new(),
            started_at: "2026-07-01T09:00:00Z".into(),
            sitting: false,
        }).unwrap();
        assert_eq!(weird.kind, "session");

        let note = create_experience(&c, &ExperienceInput {
            kind: "note".into(), title: "just a day".into(),
            intention: String::new(), setting: String::new(),
            started_at: "2026-07-02T09:00:00Z".into(),
            sitting: false,
        }).unwrap();
        assert_eq!(note.kind, "note");

        // A note is not a session: no doses, no timeline, no "end".
        let dose = log_dose(&c, &DoseInput {
            experience_id: note.id, substance_name: "MDMA".into(), amount: Some(100.0),
            unit: "mg".into(), route: "oral".into(), taken_at: "2026-07-02T10:00:00Z".into(),
            note: String::new(),
            ..Default::default()
        });
        assert!(dose.is_err());
        let ev = add_timeline_event(&c, &TimelineInput {
            experience_id: note.id, at: "2026-07-02T10:00:00Z".into(),
            note: "hm".into(), mood: String::new(), intensity: None,
        });
        assert!(ev.is_err());
        assert!(end_experience(&c, note.id, "2026-07-02T11:00:00Z", Some(5), "").is_err());

        // Editing the body doesn't flip the kind.
        let edited = update_experience(&c, note.id, &ExperienceUpdate {
            title: "just a day".into(), intention: String::new(), setting: String::new(),
            notes: "wrote some words".into(), rating: None,
            started_at: "2026-07-02T09:00:00Z".into(), ended_at: None,
            sitting: None,
        }).unwrap();
        assert_eq!(edited.kind, "note");
    }

    #[test]
    fn kind_column_is_added_to_pre_v05_journals() {
        let dir = std::env::temp_dir().join(format!("fn-migrate-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.db");

        // A journal created before `kind` existed: same table minus the column.
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE experiences (
                    id INTEGER PRIMARY KEY, title TEXT NOT NULL DEFAULT '',
                    intention TEXT NOT NULL DEFAULT '', setting TEXT NOT NULL DEFAULT '',
                    notes TEXT NOT NULL DEFAULT '', rating INTEGER,
                    started_at TEXT NOT NULL, ended_at TEXT,
                    created_at TEXT NOT NULL DEFAULT (datetime('now')));
                 INSERT INTO experiences (title, started_at) VALUES ('old', '2026-01-01T00:00:00Z');",
            ).unwrap();
        }

        // Reopening through the front door migrates it.
        let c = open(&path, None).unwrap();
        let exp = get_experience_row(&c, 1).unwrap();
        assert_eq!(exp.kind, "session", "existing rows keep their meaning");
        assert!(!exp.writeup_skipped, "and still wait for a write-up");
        drop(c);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_sitter_report_keeps_its_doses_out_of_your_own() {
        let c = mem();
        let mk = |sitting: bool, at: &str| create_experience(&c, &ExperienceInput {
            kind: "session".into(), title: String::new(), intention: String::new(),
            setting: String::new(), started_at: at.into(), sitting,
        }).unwrap();
        let mine = mk(false, "2026-11-13T08:00:00Z");
        let theirs = mk(true, "2026-11-13T10:00:00Z");
        assert!(!mine.sitting && theirs.sitting);
        dose(&c, mine.id, "Caffeine", "oral", "2026-11-13T08:00:00Z");
        dose(&c, theirs.id, "Psilocybin Mushrooms", "oral", "2026-11-13T10:00:00Z");
        // It's still a trip report in its own right: listed, with its doses.
        assert_eq!(get_experience(&c, theirs.id).unwrap().doses.len(), 1);
        assert!(list_experiences(&c).unwrap().iter().any(|e| e.experience.sitting));
        // But not part of what you've taken.
        let used: Vec<String> = usage_by_substance(&c).unwrap().into_iter().map(|u| u.substance_name).collect();
        assert_eq!(used, vec!["Caffeine".to_string()]);
    }

    #[test]
    fn an_edit_can_make_a_report_a_sitter_one_and_an_older_client_leaves_it_be() {
        let c = mem();
        let e = create_experience(&c, &ExperienceInput {
            kind: "session".into(), title: "Sitting for M".into(), intention: String::new(),
            setting: String::new(), started_at: "2026-11-13T10:00:00Z".into(), sitting: false,
        }).unwrap();
        let upd = |sitting: Option<bool>| ExperienceUpdate {
            title: e.title.clone(), intention: String::new(), setting: String::new(), notes: String::new(),
            rating: None, started_at: e.started_at.clone(), ended_at: None, sitting,
        };
        assert!(update_experience(&c, e.id, &upd(Some(true))).unwrap().sitting);
        assert!(update_experience(&c, e.id, &upd(None)).unwrap().sitting, "left out, it stays");
        assert!(!update_experience(&c, e.id, &upd(Some(false))).unwrap().sitting);
        // A JSON edit from an older phone has no `sitting` at all.
        let old: ExperienceUpdate = serde_json::from_value(serde_json::json!({
            "title": "x", "started_at": "2026-11-13T10:00:00Z", "ended_at": null, "rating": null
        })).unwrap();
        assert_eq!(old.sitting, None);
        // A plain note is never a sitter report: it has no doses to keep apart.
        let note = create_experience(&c, &ExperienceInput {
            kind: "note".into(), title: "n".into(), intention: String::new(),
            setting: String::new(), started_at: "2026-11-13T10:00:00Z".into(), sitting: true,
        }).unwrap();
        assert!(!note.sitting);
    }

    #[test]
    fn a_write_up_can_be_skipped_and_unskipped_without_changing_the_entry() {
        let c = mem();
        let e = create_experience(&c, &ExperienceInput {
            kind: "session".into(), title: "Quick one".into(), intention: String::new(),
            setting: String::new(), started_at: "2026-10-01T20:00:00Z".into(),
            sitting: false,
        }).unwrap();
        assert!(!e.writeup_skipped);
        let before = fingerprint(&serde_json::to_value(get_experience(&c, e.id).unwrap()).unwrap());
        assert!(set_writeup_skipped(&c, e.id, true).unwrap().writeup_skipped);
        let after = fingerprint(&serde_json::to_value(get_experience(&c, e.id).unwrap()).unwrap());
        assert_eq!(before, after, "a preference, not content: duplicates still match");
        assert!(!set_writeup_skipped(&c, e.id, false).unwrap().writeup_skipped);
    }

    #[test]
    fn only_exact_copies_are_removed_as_duplicates() {
        let c = mem();
        let entry = |note: &str, at: &str| {
            let e = create_experience(&c, &ExperienceInput {
                kind: "session".into(), title: "Evening".into(), intention: String::new(),
                setting: String::new(), started_at: at.into(),
                sitting: false,
            }).unwrap();
            log_dose(&c, &DoseInput {
                experience_id: e.id, substance_name: "Caffeine".into(), amount: Some(100.0),
                unit: "mg".into(), route: String::new(), taken_at: at.into(), note: note.into(),
                ..Default::default()
            }).unwrap();
            e.id
        };
        let first = entry("", "2026-08-01 20:00:00");
        entry("", "2026-08-01T20:00:00Z"); // the same, formatted by another computer
        entry("", "2026-08-01 20:00:00");
        let differs = entry("strong cup", "2026-08-01 20:00:00");

        assert_eq!(remove_duplicate_experiences(&c).unwrap(), 2);
        let left: Vec<i64> = list_experiences(&c).unwrap().iter().map(|e| e.experience.id).collect();
        assert!(left.contains(&first), "the oldest copy is kept");
        assert!(left.contains(&differs), "an entry with a word of its own is not a duplicate");
        assert_eq!(left.len(), 2);
        assert_eq!(remove_duplicate_experiences(&c).unwrap(), 0);
    }

    #[test]
    fn a_dose_keeps_what_it_was() {
        let c = mem();
        let exp = create_experience(&c, &ExperienceInput {
            kind: "session".into(),
            title: "t".into(), intention: String::new(), setting: String::new(),
            started_at: "2026-09-01T20:00:00Z".into(),
            sitting: false,
        }).unwrap();
        let fresh = DoseDetail { form: "fresh".into(), ..Default::default() };
        let (dose, _) = log_dose(&c, &DoseInput {
            experience_id: exp.id,
            substance_name: "Psilocybin Mushrooms".into(),
            amount: Some(3.0),
            unit: "g".into(),
            taken_at: "2026-09-01T20:00:00Z".into(),
            detail: fresh.clone(),
            ..Default::default()
        }).unwrap();
        assert_eq!(dose.detail, fresh);
        assert_eq!(get_experience(&c, exp.id).unwrap().doses[0].detail, fresh);

        let caps = DoseDetail {
            form: "powdered".into(),
            per_unit: Some(0.45),
            per_unit_unit: "g".into(),
            unit_label: "00 caps".into(),
            ..Default::default()
        };
        let edited = update_dose(&c, dose.id, &DoseUpdate {
            substance_name: "Psilocybin Mushrooms".into(),
            amount: Some(2.0),
            unit: "capsule".into(),
            route: String::new(),
            taken_at: "2026-09-01T20:00:00Z".into(),
            note: String::new(),
            detail: Some(caps.clone()),
        }).unwrap();
        assert_eq!(edited.detail, caps);
        // An edit that doesn't know about detail (an older phone) leaves it be.
        let older: DoseUpdate = serde_json::from_value(serde_json::json!({
            "substance_name": "Psilocybin Mushrooms", "amount": 3, "unit": "capsule",
            "taken_at": "2026-09-01T20:00:00Z",
        })).unwrap();
        assert_eq!(update_dose(&c, dose.id, &older).unwrap().detail, caps);
        // One that does can clear it.
        let cleared: DoseUpdate = serde_json::from_value(serde_json::json!({
            "substance_name": "LSD", "amount": 100, "unit": "µg",
            "taken_at": "2026-09-01T20:00:00Z", "detail": {},
        })).unwrap();
        assert!(update_dose(&c, dose.id, &cleared).unwrap().detail.is_empty());
        // On the wire the detail is plain fields next to `unit`.
        let v = serde_json::to_value(&edited).unwrap();
        assert_eq!(v["unit_label"], "00 caps");
        assert_eq!(v["per_unit"], 0.45);
    }

    #[test]
    fn an_older_journal_gets_the_dose_detail_columns() {
        let dir = std::env::temp_dir().join(format!("fn-dose-detail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.db");
        {
            // The doses table as v0.23 made it.
            let c = Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE doses (
                    id INTEGER PRIMARY KEY, experience_id INTEGER NOT NULL, substance_id INTEGER,
                    substance_name TEXT NOT NULL, amount REAL, unit TEXT NOT NULL DEFAULT 'mg',
                    route TEXT NOT NULL DEFAULT '', taken_at TEXT NOT NULL, note TEXT NOT NULL DEFAULT '');
                 INSERT INTO doses (experience_id, substance_name, amount, unit, taken_at)
                    VALUES (1, 'Kratom', 3, 'g', '2026-09-01 09:00:00');",
            )
            .unwrap();
        }
        let c = open(&path, None).unwrap();
        let d = c.query_row("SELECT * FROM doses", [], dose_from_row).unwrap();
        assert_eq!(d.substance_name, "Kratom");
        assert!(d.detail.is_empty(), "an older dose reads as 'not said'");
        drop(c);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn capsule_kinds_are_kept_per_substance() {
        let c = mem();
        let kind = |label: &str, per: f64| UnitKind {
            id: 0, substance: String::new(), label: label.into(), per_unit: per, per_unit_unit: "g".into(),
        };
        save_unit_kind(&c, "Psilocybin Mushrooms", &kind("00 caps", 0.45)).unwrap();
        save_unit_kind(&c, "Psilocybin Mushrooms", &kind("Microdose caps", 0.15)).unwrap();
        save_unit_kind(&c, "Kratom", &kind("00 caps", 0.5)).unwrap();
        // Saving a label again changes its amount rather than adding another.
        save_unit_kind(&c, "psilocybin mushrooms", &kind("00 caps", 0.4)).unwrap();
        let mine = list_unit_kinds(&c, "Psilocybin Mushrooms").unwrap();
        let got: Vec<_> = mine.iter().map(|k| (k.label.as_str(), k.per_unit)).collect();
        assert_eq!(got, vec![("00 caps", 0.4), ("Microdose caps", 0.15)]);
        delete_unit_kind(&c, mine[0].id).unwrap();
        assert_eq!(list_unit_kinds(&c, "Psilocybin Mushrooms").unwrap().len(), 1);
        assert_eq!(list_unit_kinds(&c, "Kratom").unwrap()[0].per_unit, 0.5);
    }

    #[test]
    fn a_mushroom_dose_keeps_its_strain_and_offers_it_next_time() {
        let c = mem();
        let exp = create_experience(&c, &ExperienceInput {
            kind: "session".into(),
            title: "t".into(), intention: String::new(), setting: String::new(),
            started_at: "2026-09-01T20:00:00Z".into(),
            sitting: false,
        }).unwrap();
        let dose = |at: &str, name: &str, strain: &str| {
            log_dose(&c, &DoseInput {
                experience_id: exp.id,
                substance_name: name.into(),
                amount: Some(2.0),
                unit: "g".into(),
                taken_at: at.into(),
                detail: DoseDetail { strain: strain.into(), ..Default::default() },
                ..Default::default()
            }).unwrap().0
        };
        let gt = dose("2026-09-01T20:00:00Z", "Psilocybin Mushrooms", " Golden Teacher ");
        assert_eq!(gt.detail.strain, "Golden Teacher", "saved trimmed");
        dose("2026-09-02T20:00:00Z", "Psilocybin Mushrooms", "Penis Envy");
        dose("2026-09-03T20:00:00Z", "Psilocybin Mushrooms", "golden teacher");
        dose("2026-09-04T20:00:00Z", "Psilocybin Mushrooms", "");
        dose("2026-09-05T20:00:00Z", "Psilocybin Truffles", "Tampanensis");
        // Newest first, one of each spelling, only this substance's.
        assert_eq!(list_strains(&c, "psilocybin mushrooms").unwrap(), vec!["golden teacher", "Penis Envy"]);
        assert_eq!(list_strains(&c, "Psilocybin Truffles").unwrap(), vec!["Tampanensis"]);
        assert!(list_strains(&c, "LSD").unwrap().is_empty());

        let edited = update_dose(&c, gt.id, &DoseUpdate {
            substance_name: "Psilocybin Mushrooms".into(),
            amount: Some(2.0),
            unit: "g".into(),
            route: String::new(),
            taken_at: "2026-09-01T20:00:00Z".into(),
            note: String::new(),
            detail: Some(DoseDetail { form: "dried".into(), strain: "B+".into(), ..Default::default() }),
        }).unwrap();
        assert_eq!(edited.detail.strain, "B+");
        assert_eq!(get_experience(&c, exp.id).unwrap().doses[0].detail.strain, "B+");
    }

    #[test]
    fn a_dose_without_detail_fingerprints_as_it_always_has() {
        let entry = |dose: serde_json::Value| serde_json::json!({
            "kind": "session", "title": "t", "started_at": "2026-09-01 20:00:00", "doses": [dose], "timeline": [],
        });
        let old = serde_json::json!({ "taken_at": "2026-09-01 20:00:00", "substance_name": "LSD", "amount": 100, "unit": "µg" });
        let new = serde_json::json!({
            "taken_at": "2026-09-01 20:00:00", "substance_name": "LSD", "amount": 100, "unit": "µg",
            "form": "", "per_unit": null, "per_unit_unit": "", "unit_label": "", "estimate": null, "estimate_unit": "",
            "strain": "",
        });
        assert_eq!(fingerprint(&entry(old.clone())), fingerprint(&entry(new)));
        let mut strain = old.clone();
        strain["strain"] = "Golden Teacher".into();
        assert_ne!(fingerprint(&entry(strain)), fingerprint(&entry(old.clone())));
        let mut fresh = old;
        fresh["form"] = "fresh".into();
        assert_ne!(fingerprint(&entry(fresh)), fingerprint(&entry(serde_json::json!({
            "taken_at": "2026-09-01 20:00:00", "substance_name": "LSD", "amount": 100, "unit": "µg" }))));
    }

    /// A session with the bundled reference, for dose profiles.
    fn with_reference() -> (Connection, i64) {
        let mut c = mem();
        let all = crate::pw::parse_slim(include_str!("../resources/dosewiki.json")).expect("parse bundled");
        pw_replace_all(&mut c, &all).unwrap();
        let exp = create_experience(&c, &ExperienceInput {
            kind: "session".into(),
            title: "t".into(), intention: String::new(), setting: String::new(),
            started_at: "2026-09-01T20:00:00Z".into(),
            sitting: false,
        }).unwrap();
        (c, exp.id)
    }

    fn take(c: &Connection, exp: i64, name: &str, amount: f64, unit: &str, at: &str) -> (Dose, Vec<crate::interactions::Warning>) {
        log_dose(c, &DoseInput {
            experience_id: exp,
            substance_name: name.into(),
            amount: Some(amount),
            unit: unit.into(),
            route: "oral".into(),
            taken_at: at.into(),
            ..Default::default()
        }).unwrap()
    }

    fn entry(c: &Connection, sitting: bool) -> i64 {
        create_experience(c, &ExperienceInput {
            kind: "session".into(), title: "e".into(), intention: String::new(), setting: String::new(),
            started_at: "2026-09-01T08:00:00Z".into(), sitting,
        }).unwrap().id
    }

    fn daily(w: &[crate::interactions::Warning]) -> Option<&crate::interactions::Warning> {
        w.iter().find(|w| w.b.is_empty() && w.message.contains("in 24 hours"))
    }

    #[test]
    fn acetaminophen_adds_up_across_entries_and_names() {
        let (c, morning) = with_reference();
        let evening = entry(&c, false);
        let (_, w) = take(&c, morning, "Paracetamol", 1.0, "g", "2026-09-01T08:00:00Z");
        assert!(daily(&w).is_none());
        let (_, w) = take(&c, morning, "Acetaminophen", 1000.0, "mg", "2026-09-01T14:00:00Z");
        assert!(daily(&w).is_none(), "2 g is an ordinary day: {w:?}");
        let (_, w) = take(&c, evening, "Tylenol", 1000.0, "mg", "2026-09-01T20:00:00Z");
        let d = daily(&w).expect("3 g across two entries and three names warns");
        assert_eq!((d.severity, d.a.as_str()), ("caution", "Tylenol"));
        let (_, w) = take(&c, evening, "APAP", 1500.0, "mg", "2026-09-02T02:00:00Z");
        assert_eq!(daily(&w).expect("4.5 g").severity, "danger");
    }

    #[test]
    fn a_name_in_another_entrys_interactions_is_not_that_entrys_name() {
        // Armodafinil lists Acetaminophen among its interactions, and looking it
        // up used to return Armodafinil.
        let c = bundled();
        let name = |n: &str| pw_lookup(&c, n).unwrap().map(|i| i.name);
        assert_eq!(name("Acetaminophen").as_deref(), Some("Paracetamol"));
        assert_eq!(name("acetaminophen").as_deref(), Some("Paracetamol"));
        assert_eq!(name("Nuvigil").as_deref(), Some("Armodafinil"), "real other names still match");
        assert_eq!(name("Abacavir"), None, "only ever an interaction, never a name");
    }

    #[test]
    fn tablets_with_a_strength_count_as_their_weight() {
        let (c, exp) = with_reference();
        let tablets = |n: f64, at: &str| {
            log_dose(&c, &DoseInput {
                experience_id: exp, substance_name: "Advil".into(), amount: Some(n), unit: "tablet".into(),
                route: "oral".into(), taken_at: at.into(),
                detail: DoseDetail { per_unit: Some(200.0), per_unit_unit: "mg".into(), ..Default::default() },
                ..Default::default()
            }).unwrap().1
        };
        assert!(daily(&tablets(2.0, "2026-09-01T08:00:00Z")).is_none());
        assert!(daily(&tablets(2.0, "2026-09-01T14:00:00Z")).is_none(), "800 mg is under the first step");
        let w = tablets(3.0, "2026-09-01T20:00:00Z");
        let d = daily(&w).expect("1,400 mg warns");
        assert_eq!(d.severity, "caution");
        assert!(d.message.contains("1,400 mg of ibuprofen"), "{}", d.message);
    }

    #[test]
    fn a_sitters_doses_and_the_owners_are_kept_apart() {
        let (c, own) = with_reference();
        let sat = entry(&c, true);
        take(&c, sat, "Paracetamol", 2000.0, "mg", "2026-09-01T09:00:00Z");
        take(&c, own, "Paracetamol", 1000.0, "mg", "2026-09-01T10:00:00Z");
        let (_, w) = take(&c, own, "Paracetamol", 1000.0, "mg", "2026-09-01T16:00:00Z");
        assert!(daily(&w).is_none(), "the person sat for's 2 g isn't the owner's: {w:?}");
        let (_, w) = take(&c, sat, "Paracetamol", 1000.0, "mg", "2026-09-01T15:00:00Z");
        assert!(daily(&w).is_some(), "the sat-for person's own 3 g warns");
    }

    #[test]
    fn a_dose_says_what_its_amount_tends_to_do() {
        let (c, exp) = with_reference();
        let (d, _) = take(&c, exp, "Kratom", 2.0, "g", "2026-09-01T20:00:00Z");
        assert_eq!(d.profile.as_ref().map(|p| p.key.as_str()), Some("stimulating"));
        let (d, _) = take(&c, exp, "Kratom", 7.0, "g", "2026-09-01T21:00:00Z");
        assert_eq!(d.profile.as_ref().map(|p| p.key.as_str()), Some("opioid"));
        // Read back, every dose carries its own.
        let keys: Vec<_> = get_experience(&c, exp).unwrap().doses.into_iter().map(|d| d.profile.map(|p| p.key)).collect();
        assert_eq!(keys, vec![Some("stimulating".to_string()), Some("opioid".to_string())]);
    }

    #[test]
    fn a_deliriant_amount_of_diphenhydramine_is_a_caution_on_its_own() {
        let (c, exp) = with_reference();
        let (_, w) = take(&c, exp, "Diphenhydramine", 50.0, "mg", "2026-09-01T20:00:00Z");
        assert!(!w.iter().any(|w| w.b.is_empty()), "a sleep-aid dose adds nothing of its own: {w:?}");
        let (_, w) = take(&c, exp, "Diphenhydramine", 400.0, "mg", "2026-09-01T21:00:00Z");
        let own: Vec<_> = w.iter().filter(|w| w.b.is_empty()).collect();
        assert_eq!(own.len(), 1, "{w:?}");
        assert_eq!(own[0].severity, "caution");
        assert!(own[0].message.contains("seizures"));
    }

    #[test]
    fn opioid_range_kratom_adds_to_a_depressant_warning_never_softens_it() {
        let (c, exp) = with_reference();
        take(&c, exp, "Alcohol", 3.0, "drinks", "2026-09-01T20:00:00Z");
        let (_, low) = take(&c, exp, "Kratom", 2.0, "g", "2026-09-01T20:30:00Z");
        let (_, high) = take(&c, exp, "Kratom", 7.0, "g", "2026-09-01T21:00:00Z");
        let pair = |ws: &Vec<crate::interactions::Warning>| {
            ws.iter().find(|w| (w.a.eq_ignore_ascii_case("kratom") || w.b.eq_ignore_ascii_case("kratom")) && (w.a.eq_ignore_ascii_case("alcohol") || w.b.eq_ignore_ascii_case("alcohol"))).cloned()
        };
        let before = pair(&low).expect("kratom with alcohol is already flagged");
        let after = pair(&high).expect("still flagged");
        assert_eq!(after.severity, before.severity, "never softened");
        assert!(after.message.contains("acts more like an opioid"), "{}", after.message);
    }

    #[test]
    fn stimulant_range_kratom_with_a_stimulant_gets_a_note() {
        let (c, exp) = with_reference();
        take(&c, exp, "Amphetamine", 10.0, "mg", "2026-09-01T20:00:00Z");
        let (_, w) = take(&c, exp, "Kratom", 2.0, "g", "2026-09-01T20:30:00Z");
        assert!(w.iter().any(|w| w.message.contains("kratom tends to be stimulating") && w.severity == "note"), "{w:?}");
    }

    #[test]
    fn a_night_is_rated_once_and_can_be_taken_back() {
        let c = mem();
        assert!(!sleep_checkin_on(&c).unwrap(), "off until asked for");
        set_setting(&c, "sleep_checkin", Some("on")).unwrap();
        assert!(sleep_checkin_on(&c).unwrap());
        log_sleep(&c, "2026-10-05", Some(2)).unwrap();
        log_sleep(&c, "2026-10-05", Some(4)).unwrap();
        log_sleep(&c, "2026-10-04", Some(3)).unwrap();
        assert_eq!(sleep_rating(&c, "2026-10-05").unwrap(), Some(4));
        let nights: Vec<_> = sleep_nights(&c).unwrap().into_iter().map(|n| (n.night, n.rating)).collect();
        assert_eq!(nights, vec![("2026-10-04".to_string(), 3), ("2026-10-05".to_string(), 4)]);
        log_sleep(&c, "2026-10-05", None).unwrap();
        assert_eq!(sleep_rating(&c, "2026-10-05").unwrap(), None);
    }

    #[test]
    fn duplicates_are_cleared_once_on_the_first_open_after_updating() {
        let dir = std::env::temp_dir().join(format!("fn-dedupe-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.db");
        {
            let c = open(&path, None).unwrap();
            c.pragma_update(None, "user_version", 0).unwrap(); // as left by v0.13.2
            for _ in 0..2 {
                c.execute("INSERT INTO experiences (title, started_at) VALUES ('twice', '2026-09-01 10:00:00')", []).unwrap();
            }
        }
        let c = open(&path, None).unwrap();
        assert_eq!(list_experiences(&c).unwrap().len(), 1);
        drop(c);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Uses the bundled DoseWiki snapshot (no network). MDMA + Tramadol is a
    // graded "dangerous" interaction on both sides, so it must surface at log time.
    #[test]
    fn pw_interactions_flag_mdma_tramadol() {
        let mut c = mem();
        let all = crate::pw::parse_slim(include_str!("../resources/dosewiki.json")).expect("parse bundled");
        pw_replace_all(&mut c, &all).unwrap();

        let exp = create_experience(&c, &ExperienceInput {
            kind: "session".into(),
            title: "t".into(), intention: String::new(), setting: String::new(),
            started_at: "2026-01-01T00:00:00Z".into(),
            sitting: false,
        }).unwrap();
        let mut last = Vec::new();
        for (name, at) in [("MDMA", "2026-01-01T00:00:00Z"), ("Tramadol", "2026-01-01T01:00:00Z")] {
            let (_d, w) = log_dose(&c, &DoseInput {
                experience_id: exp.id, substance_name: name.into(), amount: Some(50.0),
                unit: "mg".into(), route: "oral".into(), taken_at: at.into(), note: String::new(),
                ..Default::default()
            }).unwrap();
            last = w;
        }
        assert!(last.iter().any(|x| x.severity == "danger" && x.message.contains("DoseWiki")),
            "expected a DoseWiki danger warning for MDMA + Tramadol, got {last:?}");
    }

    // The combo checker is what people consult *before* dosing, so it must not know
    // less than the dose log does. MDMA + Tramadol is flagged only by DoseWiki's
    // graded lists — no class rule covers it — so this pair is precisely the one
    // that used to sail through the checker while being flagged at log time.
    #[test]
    fn the_combo_checker_knows_everything_the_dose_log_knows() {
        let mut c = mem();
        let all = crate::pw::parse_slim(include_str!("../resources/dosewiki.json")).expect("parse bundled");
        pw_replace_all(&mut c, &all).unwrap();

        let pair = ["MDMA".to_string(), "Tramadol".to_string()];
        let w = combo_warnings(&c, &pair);
        assert!(w.iter().any(|x| x.severity == "danger" && x.message.contains("DoseWiki")),
            "combo checker missed the DoseWiki danger for MDMA + Tramadol, got {w:?}");

        // ...and the class-rule backstop still fires for pairs DoseWiki may not list.
        let pair = ["Heroin".to_string(), "Xanax".to_string()];
        let w = combo_warnings(&c, &pair);
        assert!(w.iter().any(|x| x.severity == "danger"),
            "expected a danger warning for opioid + benzodiazepine, got {w:?}");

        // One warning per pair, never a duplicate from the two sources.
        let three = ["MDMA".to_string(), "Tramadol".to_string(), "Alcohol".to_string()];
        let w = combo_warnings(&c, &three);
        let mut pairs: Vec<(String, String)> = w
            .iter()
            .map(|x| if x.a <= x.b { (x.a.clone(), x.b.clone()) } else { (x.b.clone(), x.a.clone()) })
            .collect();
        pairs.sort();
        let before = pairs.len();
        pairs.dedup();
        assert_eq!(before, pairs.len(), "a pair was warned about twice: {w:?}");
    }
    fn bundled() -> Connection {
        let mut c = mem();
        let all = crate::pw::parse_slim(include_str!("../resources/dosewiki.json")).unwrap();
        pw_replace_all(&mut c, &all).unwrap();
        c
    }

    #[test]
    fn only_some_experiences_ask_for_a_write_up() {
        let c = bundled();
        let entry = |names: &[&str]| {
            let e = create_experience(&c, &ExperienceInput { kind: "session".into(), title: names.join("+"), intention: String::new(), setting: String::new(), started_at: "2026-10-01T20:00:00Z".into(), sitting: false }).unwrap();
            for n in names {
                dose(&c, e.id, n, "oral", "2026-10-01T20:00:00Z");
            }
            e.id
        };
        let cases: &[(&[&str], bool)] = &[
            (&["Alcohol"], false),
            (&["dexamp"], false),
            (&["1,4-Butanediol"], false),
            (&["Alcohol", "dexamp", "14b"], false),
            (&["Cannabis"], false),
            (&["LSD"], true),
            (&["MDMA"], true),
            (&["Ketamine"], true),
            (&["Alcohol", "acid"], true),
            (&["my own blend"], true),
            (&[], true),
        ];
        let ids: Vec<(i64, bool, String)> = cases.iter().map(|(n, want)| (entry(n), *want, n.join("+"))).collect();
        let list = list_experiences(&c).unwrap();
        for (id, want, what) in ids {
            let got = list.iter().find(|e| e.experience.id == id).unwrap().writeup_expected;
            assert_eq!(got, want, "{what}");
        }
    }

    /// The phone's offline checker answers from `MemReference`, the desktop from
    /// this database. Every name, street name, class and route in the reference,
    /// plus a few awkward strings, must find the same entry both ways, and the
    /// same pairs must warn the same way.
    #[test]
    fn the_phones_offline_reference_answers_exactly_as_the_journal_does() {
        use field_notes_core::check::{MemReference, Reference};
        let c = bundled();
        let all = crate::pw::parse_slim(include_str!("../resources/dosewiki.json")).unwrap();
        let mem = MemReference::new(all.clone());
        let mut probes: Vec<String> = vec!["molly".into(), "LSD".into(), "k".into(), "x".into(), "nothing at all".into(), "5-meo".into(), "3meopcp".into(), "3 meo".into(), "2cb".into(), "5meodmt".into()];
        for s in &all {
            probes.push(s.name.clone());
            probes.push(s.name.to_uppercase());
            probes.extend(s.common_names.iter().cloned());
            probes.extend(s.psychoactive.iter().cloned());
            probes.extend(s.chemical.iter().cloned());
            probes.extend(s.roas.iter().map(|r| r.name.clone()));
        }
        // Case can't matter to either side, so one spelling of each is enough.
        let mut seen = std::collections::HashSet::new();
        probes.retain(|p| seen.insert(p.to_lowercase()));
        for p in &probes {
            let db = pw_lookup(&c, p).unwrap().map(|i| i.name);
            assert_eq!(db, mem.lookup(p).map(|i| i.name), "lookup of {p:?}");
        }
        let names: Vec<String> = ["MDMA", "LSD", "Tramadol", "Alcohol", "Ketamine", "Cocaine", "Etizolam", "1,4-Butanediol", "Lithium", "Mephedrone", "5-MeO-DMT", "DMT"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let render = |w: Vec<crate::interactions::Warning>| serde_json::to_string(&w).unwrap();
        for a in &names {
            for b in &names {
                let pair = vec![a.clone(), b.clone()];
                assert_eq!(render(combo_warnings(&c, &pair)), render(field_notes_core::check::combo_warnings(&mem, &pair)), "{a} + {b}");
            }
        }
    }

    fn dose(c: &Connection, exp: i64, name: &str, route: &str, at: &str) -> Vec<crate::interactions::Warning> {
        log_dose(c, &DoseInput {
            experience_id: exp, substance_name: name.into(), amount: None, unit: "mg".into(),
            route: route.into(), taken_at: at.into(), note: String::new(),
            ..Default::default()
        }).unwrap().1
    }

    fn session(c: &Connection) -> i64 {
        create_experience(c, &ExperienceInput {
            kind: "session".into(), title: "t".into(), intention: String::new(), setting: String::new(),
            started_at: "2025-12-31T17:30:00Z".into(),
            sitting: false,
        }).unwrap().id
    }

    #[test]
    fn wildcard_families_match_their_members_only() {
        assert!(family_match("5-meo-xxt", "5-meo-dmt"));
        assert!(family_match("5-meo-xxt", "5-meo-mipt"));
        assert!(!family_match("5-meo-xxt", "dmt"));
        assert!(family_match("2c-x", "2c-d"));
        assert!(family_match("2c-t-x", "2c-t-2"));
        assert!(!family_match("2c-t-x", "2c-d"));
        let c = bundled();
        let dmt = pw_lookup(&c, "DMT").unwrap().unwrap();
        assert!(!matches_interaction("5-MeO-xxT tryptamines", &dmt), "DMT is not a 5-MeO tryptamine");
        let fivemeo = pw_lookup(&c, "5-MeO-DMT").unwrap().unwrap();
        assert!(matches_interaction("5-MeO-xxT tryptamines", &fivemeo));
        let twocd = pw_lookup(&c, "2C-D").unwrap().unwrap();
        assert!(matches_interaction("2C-x compounds", &twocd));
    }

    #[test]
    fn butanediol_gets_ghb_warnings_and_rilmazafone_is_a_benzo() {
        let c = bundled();
        let w = combo_warnings(&c, &["1,4-Butanediol".into(), "Etizolam".into()]);
        assert!(w.iter().any(|x| x.severity == "danger"), "{w:?}");
        let w = combo_warnings(&c, &["1,4-Butanediol".into(), "Rilmazafone".into()]);
        assert!(!w.is_empty(), "GHB-class + benzo must warn: {w:?}");
    }

    #[test]
    fn only_overlapping_doses_combine() {
        let c = bundled();
        let exp = session(&c);
        // DMT lasts well under an hour; MDMA six. Hours apart, they never meet.
        dose(&c, exp, "DMT", "vaporized", "2025-12-31T18:00:00Z");
        let w = dose(&c, exp, "MDMA", "oral", "2025-12-31T23:00:00Z");
        assert!(w.is_empty(), "{w:?}");
        // A benzo inside the 1,4-B window does.
        dose(&c, exp, "1,4-Butanediol", "oral", "2026-01-01T02:12:00Z");
        let w = dose(&c, exp, "Etizolam", "oral", "2026-01-01T03:00:00Z");
        assert!(w.iter().any(|x| x.severity == "danger" && [&x.a, &x.b].iter().any(|n| n.as_str() == "Etizolam")), "{w:?}");
        // MDMA at 23:00 is still active at 02:12 (6h + margin), so that pair stays too.
        assert!(w.iter().any(|x| [&x.a, &x.b].iter().any(|n| n.as_str() == "MDMA")), "{w:?}");
    }

    #[test]
    fn mdma_and_mephedrone_is_a_caution_with_advice() {
        let c = bundled();
        let w = combo_warnings(&c, &["MDMA".into(), "Mephedrone".into()]);
        let w = w.iter().find(|x| [&x.a, &x.b].iter().any(|n| n.as_str() == "Mephedrone")).expect("flagged");
        assert_eq!(w.severity, "caution");
        assert!(w.advice.iter().any(|a| a.contains("serotonin toxicity")), "{:?}", w.advice);
        let w = combo_warnings(&c, &["1,4-Butanediol".into(), "Etizolam".into()]);
        assert!(w[0].advice.iter().any(|a| a.contains("recovery position")), "{:?}", w[0].advice);
    }

}
