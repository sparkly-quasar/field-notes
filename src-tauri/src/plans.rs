// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Plans: an experience laid out before it happens (ROADMAP.md, "Shipped in v0.40.0: Plan").
//! What, how much, when, why and where, so every warning and dose-tier label
//! comes up while there's still time to change it.
//!
//! The rules this module keeps (owner's decisions, 2026-12-12):
//!
//! - **Plans are their own section, not experiences.** A plan lives in its own
//!   table and is never listed with trip reports.
//! - **Planned doses are never taken doses.** They're held inside the plan row as
//!   JSON, not in `doses`, so no query over doses (Today, Stats, the combination
//!   checks on what's been taken, the Companion) can count one by mistake.
//! - **A plan is a record of intent.** Saving and discarding one runs with
//!   SQLite's `secure_delete` on, so what's replaced or removed is overwritten
//!   rather than left in free pages, and the write-ahead log is checkpointed
//!   after a discard. Plans aren't part of Obsidian export or PDFs.
//!
//! - **A trip report is never matched to a plan by time.** The person says
//!   which trip report a plan was for, or that it didn't happen ([`link`]); the
//!   screen then sets the two side by side. Since 2026-12-15 (owner's decision)
//!   "Start trip report" on a plan starts one and links it the same way: their
//!   pick again. The first planned dose is filled in on the live view, never
//!   logged: nothing here or there records a dose that wasn't taken.
//! - **The prep list is a reminder, never a gate.** Ticks are saved with the plan
//!   and nothing waits on them.
//! - **Tagging someone in a plan** (owner's decisions, 2026-12-15). Under
//!   "Who'll be there", the person can tag someone who shares the server, from
//!   the same list dose tagging uses: only people who have each let the other
//!   tag them (tagging.rs). Their server id and the name they went by are saved
//!   in this plan. Saving sends each newly tagged person a heads-up: the plan's
//!   name and when it starts. The person can opt in to sending a copy instead
//!   (also the setting, and what's planned when), and to amounts on top of that
//!   ([`PlanShare`], [`shared`]). The intention, limits, prep list, notes and
//!   how it went never travel. Planning to be on your own leaves nobody tagged.
//!
//! Nothing here judges an amount: the frontend shows each substance's reference
//! ranges and says where the entered amount falls. No amount is ever suggested.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const SCHEMA: &str = r#"
-- Plans (plans.rs). Planned doses are JSON inside the row on purpose: they must
-- never be reachable by a query over `doses`.
CREATE TABLE IF NOT EXISTS plans (
    id          INTEGER PRIMARY KEY,
    title       TEXT NOT NULL DEFAULT '',
    starts_at   TEXT NOT NULL,
    intention   TEXT NOT NULL DEFAULT '',
    setting     TEXT NOT NULL DEFAULT '',
    company     TEXT NOT NULL DEFAULT '',
    limits      TEXT NOT NULL DEFAULT '',
    doses       TEXT NOT NULL DEFAULT '[]',
    prep        TEXT NOT NULL DEFAULT '{}',
    -- People tagged as being there: [{"id": server person id, "name": ...}].
    people      TEXT NOT NULL DEFAULT '[]',
    -- What a tag sends: {"copy": bool, "amounts": bool}. A heads-up by default.
    share       TEXT NOT NULL DEFAULT '{}',
    -- The trip report the person said this plan was for (their pick), or that
    -- it didn't happen. Never both.
    experience_id INTEGER REFERENCES experiences(id) ON DELETE SET NULL,
    not_happened  INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at  TEXT NOT NULL DEFAULT (datetime('now'))
);
"#;

/// Bring a plans table from before the prep list and the link up to date.
/// `CREATE TABLE IF NOT EXISTS` won't touch an existing one.
pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    for (col, def) in [
        ("prep", "TEXT NOT NULL DEFAULT '{}'"),
        ("experience_id", "INTEGER REFERENCES experiences(id) ON DELETE SET NULL"),
        ("not_happened", "INTEGER NOT NULL DEFAULT 0"),
        ("people", "TEXT NOT NULL DEFAULT '[]'"),
        ("share", "TEXT NOT NULL DEFAULT '{}'"),
    ] {
        let has: i64 = conn.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('plans') WHERE name = ?1",
            [col],
            |r| r.get(0),
        )?;
        if has == 0 {
            conn.execute_batch(&format!("ALTER TABLE plans ADD COLUMN {col} {def}"))?;
        }
    }
    Ok(())
}

/// The prep list's own items, by key: `PREP` in plan.ts has their words, and a
/// test checks the two lists agree.
pub const PREP_KEYS: &[&str] = &["tested", "meds", "people", "help", "water", "home", "rest"];
/// Most items of the person's own on one prep list, and how long one may be.
pub const MAX_OWN_PREP: usize = 20;
const MAX_PREP_TEXT: usize = 200;

/// The prep list: which of its own items are ticked, and any the person added.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Prep {
    #[serde(default)]
    pub done: Vec<String>,
    #[serde(default)]
    pub own: Vec<OwnPrep>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OwnPrep {
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

/// Who'll be there: `""` (not said), `"solo"`, `"sitter"` or `"others"`.
pub const COMPANY: &[&str] = &["", "solo", "sitter", "others"];

/// Most planned doses one plan holds. A plan is a few substances and maybe a
/// booster, not a log.
pub const MAX_DOSES: usize = 24;
/// How far from the start a planned dose may sit, in minutes: an hour before
/// (a pretreatment) to a day after.
pub const OFFSET_MIN: i64 = -60;
pub const OFFSET_MAX: i64 = 24 * 60;
const MAX_TEXT: usize = 4000;
const MAX_NAME: usize = 120;

/// Most people one plan tags.
pub const MAX_PEOPLE: usize = 20;

/// Someone who shares the server, tagged as being there. `name` is the name they
/// went by when tagged, so the plan still reads right with no server to ask.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlanPerson {
    pub id: u32,
    pub name: String,
}

/// What tagging someone in this plan sends them. Neither set: a heads-up, the
/// plan's name and when it starts. `copy`: also the setting, and each planned
/// substance with its route and timing. `amounts` (only with `copy`): the amounts
/// too.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct PlanShare {
    #[serde(default)]
    pub copy: bool,
    #[serde(default)]
    pub amounts: bool,
}

/// What travels when someone is tagged in `p`, as [`PlanShare`] says, and never
/// more: no intention, limits, prep list, dose notes, other people tagged, or
/// how it went.
pub fn shared(p: &Plan) -> crate::tagging::TaggedPlan {
    let copy = p.share.copy;
    let amounts = copy && p.share.amounts;
    crate::tagging::TaggedPlan {
        title: p.title.clone(),
        starts_at: p.starts_at.clone(),
        copy,
        amounts,
        setting: if copy { p.setting.clone() } else { String::new() },
        doses: if copy {
            p.doses
                .iter()
                .map(|d| PlannedDose {
                    substance_name: d.substance_name.clone(),
                    amount: if amounts { d.amount } else { None },
                    unit: if amounts { d.unit.clone() } else { String::new() },
                    route: d.route.clone(),
                    offset_min: d.offset_min,
                    note: String::new(),
                })
                .collect()
        } else {
            vec![]
        },
    }
}

/// One planned dose: a substance, an amount the person chose, and when, as
/// minutes from the plan's start.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlannedDose {
    pub substance_name: String,
    #[serde(default)]
    pub amount: Option<f64>,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub route: String,
    #[serde(default)]
    pub offset_min: i64,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Plan {
    pub id: i64,
    pub title: String,
    /// When it's meant to start, as the frontend gives it (ISO-8601).
    pub starts_at: String,
    pub intention: String,
    pub setting: String,
    pub company: String,
    /// People who share the server, tagged as being there.
    pub people: Vec<PlanPerson>,
    /// What tagging someone sends them.
    pub share: PlanShare,
    /// Limits the person is setting for themselves, in their own words
    /// ("no redose after T+2h").
    pub limits: String,
    pub doses: Vec<PlannedDose>,
    pub prep: Prep,
    /// The trip report the person said this was for, if they have.
    pub experience_id: Option<i64>,
    /// The person said it didn't happen.
    pub not_happened: bool,
    pub created_at: String,
    pub updated_at: String,
}

/// A plan as the frontend sends it: no `id` makes a new one.
#[derive(Debug, Clone, Deserialize)]
pub struct PlanIn {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub title: String,
    pub starts_at: String,
    #[serde(default)]
    pub intention: String,
    #[serde(default)]
    pub setting: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub people: Vec<PlanPerson>,
    #[serde(default)]
    pub share: PlanShare,
    #[serde(default)]
    pub limits: String,
    #[serde(default)]
    pub doses: Vec<PlannedDose>,
    #[serde(default)]
    pub prep: Prep,
}

/// Check and tidy a plan before it's stored. Rows with no substance are dropped
/// (a blank row left in the form); anything else that's off is refused with a
/// sentence the person can act on.
pub fn clean(mut p: PlanIn) -> Result<PlanIn, String> {
    p.title = p.title.trim().to_string();
    p.starts_at = p.starts_at.trim().to_string();
    if p.starts_at.is_empty() {
        return Err("When is it meant to start? Give a date and time.".into());
    }
    if !COMPANY.contains(&p.company.as_str()) {
        return Err(format!("Not a choice for who'll be there: {}", p.company));
    }
    // On your own means nobody else is there to tag.
    if p.company == "solo" {
        p.people.clear();
    }
    let mut people: Vec<PlanPerson> = Vec::new();
    for mut who in std::mem::take(&mut p.people) {
        who.name = who.name.trim().to_string();
        if who.name.is_empty() || who.name.chars().count() > MAX_NAME {
            return Err("Someone tagged in this plan has no name Field Notes can show.".into());
        }
        if !people.iter().any(|x| x.id == who.id) {
            people.push(who);
        }
    }
    if people.len() > MAX_PEOPLE {
        return Err(format!("A plan tags at most {MAX_PEOPLE} people."));
    }
    p.people = people;
    // Amounts only ever go with a copy.
    p.share.amounts &= p.share.copy;
    for (what, s) in [("title", &p.title), ("intention", &p.intention), ("setting", &p.setting), ("limits", &p.limits)] {
        if s.chars().count() > MAX_TEXT {
            return Err(format!("The {what} is too long to save. Try a shorter one."));
        }
    }
    p.doses.retain(|d| !d.substance_name.trim().is_empty());
    if p.doses.len() > MAX_DOSES {
        return Err(format!("A plan holds at most {MAX_DOSES} doses."));
    }
    for d in &mut p.doses {
        d.substance_name = d.substance_name.trim().to_string();
        d.unit = d.unit.trim().to_string();
        d.route = d.route.trim().to_string();
        d.note = d.note.trim().to_string();
        if d.substance_name.chars().count() > MAX_NAME || d.note.chars().count() > MAX_TEXT {
            return Err(format!("{}: that's too long to save.", d.substance_name.chars().take(40).collect::<String>()));
        }
        if let Some(a) = d.amount {
            if !(a.is_finite() && a >= 0.0) {
                return Err(format!("{}: the amount isn't a number Field Notes can use.", d.substance_name));
            }
        }
        if !(OFFSET_MIN..=OFFSET_MAX).contains(&d.offset_min) {
            return Err(format!("{}: a planned dose has to be within a day of the start.", d.substance_name));
        }
    }
    // In the order they're meant to happen, so the list reads as a timeline.
    p.doses.sort_by_key(|d| d.offset_min);

    let mut done: Vec<String> = Vec::new();
    for k in &p.prep.done {
        if !PREP_KEYS.contains(&k.as_str()) {
            return Err(format!("Not an item on the prep list: {k}"));
        }
        if !done.contains(k) {
            done.push(k.clone());
        }
    }
    p.prep.done = done;
    for o in &mut p.prep.own {
        o.text = o.text.trim().to_string();
    }
    p.prep.own.retain(|o| !o.text.is_empty());
    if p.prep.own.len() > MAX_OWN_PREP {
        return Err(format!("A prep list holds at most {MAX_OWN_PREP} items of your own."));
    }
    if p.prep.own.iter().any(|o| o.text.chars().count() > MAX_PREP_TEXT) {
        return Err("One of your prep items is too long to save. Try a shorter one.".into());
    }
    Ok(p)
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Plan> {
    let doses: String = r.get(7)?;
    let prep: String = r.get(10)?;
    let people: String = r.get(13)?;
    let share: String = r.get(14)?;
    Ok(Plan {
        id: r.get(0)?,
        title: r.get(1)?,
        starts_at: r.get(2)?,
        intention: r.get(3)?,
        setting: r.get(4)?,
        company: r.get(5)?,
        people: serde_json::from_str(&people).unwrap_or_default(),
        share: serde_json::from_str(&share).unwrap_or_default(),
        limits: r.get(6)?,
        // A row that won't parse shows as a plan with no doses, not an error
        // that hides every other plan.
        doses: serde_json::from_str(&doses).unwrap_or_default(),
        prep: serde_json::from_str(&prep).unwrap_or_default(),
        experience_id: r.get(11)?,
        not_happened: r.get::<_, i64>(12)? != 0,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
    })
}

const COLS: &str =
    "id, title, starts_at, intention, setting, company, limits, doses, created_at, updated_at, prep, experience_id, not_happened, people, share";

/// Every plan, the soonest start first.
pub fn list(conn: &Connection) -> rusqlite::Result<Vec<Plan>> {
    let mut stmt = conn.prepare(&format!("SELECT {COLS} FROM plans ORDER BY starts_at, id"))?;
    let plans = stmt.query_map([], row)?.collect();
    plans
}

pub fn get(conn: &Connection, id: i64) -> rusqlite::Result<Option<Plan>> {
    conn.query_row(&format!("SELECT {COLS} FROM plans WHERE id = ?1"), [id], row).optional()
}

/// Run `f` with `secure_delete` on, then put it back as it was: what a plan
/// write replaces or removes is overwritten, not left in free pages.
fn securely<T>(conn: &Connection, f: impl FnOnce() -> rusqlite::Result<T>) -> rusqlite::Result<T> {
    let before: i64 = conn.query_row("PRAGMA secure_delete", [], |r| r.get(0))?;
    conn.pragma_update(None, "secure_delete", 1)?;
    let out = f();
    let _ = conn.pragma_update(None, "secure_delete", before);
    out
}

/// Add a plan, or replace the one with this id. Returns it as stored, or `None`
/// when the id names no plan (it was discarded meanwhile).
pub fn save(conn: &Connection, p: &PlanIn) -> rusqlite::Result<Option<Plan>> {
    let doses = serde_json::to_string(&p.doses).unwrap_or_else(|_| "[]".into());
    let prep = serde_json::to_string(&p.prep).unwrap_or_else(|_| "{}".into());
    let people = serde_json::to_string(&p.people).unwrap_or_else(|_| "[]".into());
    let share = serde_json::to_string(&p.share).unwrap_or_else(|_| "{}".into());
    securely(conn, || {
        let id = match p.id {
            Some(id) => {
                let n = conn.execute(
                    "UPDATE plans SET title = ?2, starts_at = ?3, intention = ?4, setting = ?5, company = ?6,
                         limits = ?7, doses = ?8, prep = ?9, people = ?10, share = ?11,
                         updated_at = datetime('now')
                     WHERE id = ?1",
                    params![id, p.title, p.starts_at, p.intention, p.setting, p.company, p.limits, doses, prep, people, share],
                )?;
                if n == 0 {
                    return Ok(None);
                }
                id
            }
            None => {
                conn.execute(
                    "INSERT INTO plans (title, starts_at, intention, setting, company, limits, doses, prep, people, share)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![p.title, p.starts_at, p.intention, p.setting, p.company, p.limits, doses, prep, people, share],
                )?;
                conn.last_insert_rowid()
            }
        };
        get(conn, id)
    })
}

/// What became of a plan, in the person's words: the trip report it was for,
/// that it didn't happen, or (both unset) not said yet.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Outcome {
    Unsaid,
    NotHappened,
    Was { experience_id: i64 },
}

/// Record what became of a plan. A trip report must be one of the person's own
/// experiences (not a plain note, and not one kept as a sitter: those doses are
/// someone else's). Returns the plan as stored, `None` when it's gone.
pub fn link(conn: &Connection, id: i64, outcome: Outcome) -> Result<Option<Plan>, String> {
    let s = |e: rusqlite::Error| e.to_string();
    let (exp, not) = match outcome {
        Outcome::Unsaid => (None, false),
        Outcome::NotHappened => (None, true),
        Outcome::Was { experience_id } => {
            let row: Option<(String, i64)> = conn
                .query_row(
                    "SELECT kind, COALESCE(sitting, 0) FROM experiences WHERE id = ?1",
                    [experience_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(s)?;
            match row {
                None => return Err("That trip report isn't in your journal any more.".into()),
                Some((kind, _)) if kind != "session" => {
                    return Err("That's a note, not a trip report.".into())
                }
                Some((_, sitting)) if sitting != 0 => {
                    return Err("That trip report was kept as a sitter: its doses are someone else's.".into())
                }
                _ => (Some(experience_id), false),
            }
        }
    };
    let n = conn
        .execute(
            "UPDATE plans SET experience_id = ?2, not_happened = ?3, updated_at = datetime('now') WHERE id = ?1",
            params![id, exp, not as i64],
        )
        .map_err(s)?;
    if n == 0 {
        return Ok(None);
    }
    get(conn, id).map_err(s)
}

/// Discard a plan and leave nothing of it behind in the database file: deleted
/// with `secure_delete` on, then the write-ahead log checkpointed and truncated
/// so no copy of the page waits there either. A backup taken earlier still
/// holds it; that's the backup's to keep.
pub fn delete(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    securely(conn, || conn.execute("DELETE FROM plans WHERE id = ?1", [id]))?;
    let _ = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        let dir = std::env::temp_dir().join(format!("fn-plans-{}-{}", std::process::id(), rand_suffix()));
        crate::db::open(&dir.join("journal.db"), None).unwrap()
    }
    fn rand_suffix() -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        N.fetch_add(1, Ordering::Relaxed)
    }
    fn dose(name: &str, amount: Option<f64>, offset: i64) -> PlannedDose {
        PlannedDose {
            substance_name: name.into(),
            amount,
            unit: "mg".into(),
            route: "oral".into(),
            offset_min: offset,
            note: String::new(),
        }
    }
    fn plan(doses: Vec<PlannedDose>) -> PlanIn {
        PlanIn {
            id: None,
            title: "  Saturday  ".into(),
            starts_at: "2026-12-19T20:00:00.000Z".into(),
            intention: "Rest".into(),
            setting: "Home".into(),
            company: "sitter".into(),
            people: vec![],
            share: PlanShare::default(),
            limits: "No redose after T+2h".into(),
            doses,
            prep: Prep::default(),
        }
    }
    fn experience(c: &Connection, kind: &str, sitting: bool) -> i64 {
        c.execute(
            "INSERT INTO experiences (kind, title, started_at, sitting) VALUES (?1, 'x', '2026-12-19T20:30:00Z', ?2)",
            params![kind, sitting as i64],
        )
        .unwrap();
        c.last_insert_rowid()
    }

    #[test]
    fn saves_lists_updates_and_discards() {
        let c = conn();
        let p = clean(plan(vec![dose("MDMA", Some(80.0), 120), dose("MDMA", Some(100.0), 0)])).unwrap();
        let saved = save(&c, &p).unwrap().unwrap();
        assert_eq!(saved.title, "Saturday");
        // Kept in the order they're meant to happen.
        assert_eq!(saved.doses.iter().map(|d| d.offset_min).collect::<Vec<_>>(), vec![0, 120]);

        let mut edit = clean(plan(vec![dose("LSD", Some(0.1), 0)])).unwrap();
        edit.id = Some(saved.id);
        let changed = save(&c, &edit).unwrap().unwrap();
        assert_eq!(changed.id, saved.id);
        assert_eq!(changed.doses.len(), 1);
        assert_eq!(list(&c).unwrap().len(), 1);

        delete(&c, saved.id).unwrap();
        assert!(list(&c).unwrap().is_empty());
        // Saving over a discarded plan doesn't bring it back.
        assert!(save(&c, &edit).unwrap().is_none());
    }

    #[test]
    fn planned_doses_are_never_doses() {
        let c = conn();
        save(&c, &clean(plan(vec![dose("Ketamine", Some(50.0), 0)])).unwrap()).unwrap();
        let n: i64 = c.query_row("SELECT COUNT(*) FROM doses", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
        let e: i64 = c.query_row("SELECT COUNT(*) FROM experiences", [], |r| r.get(0)).unwrap();
        assert_eq!(e, 0);
    }

    #[test]
    fn discarding_overwrites_the_plan() {
        let c = conn();
        let marker = "a-very-particular-intention-7f3a";
        let mut p = clean(plan(vec![])).unwrap();
        p.intention = marker.into();
        let saved = save(&c, &p).unwrap().unwrap();
        delete(&c, saved.id).unwrap();
        let path: String = c.query_row("PRAGMA database_list", [], |r| r.get(2)).unwrap();
        drop(c);
        let mut bytes = std::fs::read(&path).unwrap();
        bytes.extend(std::fs::read(format!("{path}-wal")).unwrap_or_default());
        let found = bytes.windows(marker.len()).any(|w| w == marker.as_bytes());
        assert!(!found, "a discarded plan's text is still in the file");
    }

    #[test]
    fn the_person_says_which_trip_report_a_plan_was_for() {
        let c = conn();
        let p = save(&c, &clean(plan(vec![dose("MDMA", Some(100.0), 0)])).unwrap()).unwrap().unwrap();
        assert_eq!((p.experience_id, p.not_happened), (None, false), "nothing is assumed");

        let trip = experience(&c, "session", false);
        let linked = link(&c, p.id, Outcome::Was { experience_id: trip }).unwrap().unwrap();
        assert_eq!((linked.experience_id, linked.not_happened), (Some(trip), false));
        // Editing the plan keeps what became of it.
        let mut edit = clean(plan(vec![dose("MDMA", Some(80.0), 0)])).unwrap();
        edit.id = Some(p.id);
        assert_eq!(save(&c, &edit).unwrap().unwrap().experience_id, Some(trip));

        let not = link(&c, p.id, Outcome::NotHappened).unwrap().unwrap();
        assert_eq!((not.experience_id, not.not_happened), (None, true));
        let back = link(&c, p.id, Outcome::Unsaid).unwrap().unwrap();
        assert_eq!((back.experience_id, back.not_happened), (None, false));

        // Only the person's own trip reports.
        let note = experience(&c, "note", false);
        let sat = experience(&c, "session", true);
        assert!(link(&c, p.id, Outcome::Was { experience_id: note }).is_err());
        assert!(link(&c, p.id, Outcome::Was { experience_id: sat }).is_err());
        assert!(link(&c, p.id, Outcome::Was { experience_id: 9999 }).is_err());

        // Deleting the trip report leaves the plan, unlinked.
        link(&c, p.id, Outcome::Was { experience_id: trip }).unwrap();
        c.execute("DELETE FROM experiences WHERE id = ?1", [trip]).unwrap();
        assert_eq!(get(&c, p.id).unwrap().unwrap().experience_id, None);
        assert!(link(&c, 4242, Outcome::NotHappened).unwrap().is_none());
    }

    #[test]
    fn the_prep_list_keeps_ticks_and_the_persons_own_items() {
        let c = conn();
        let mut p = plan(vec![]);
        p.prep = Prep {
            done: vec!["tested".into(), "water".into(), "tested".into()],
            own: vec![
                OwnPrep { text: "  Charge the speaker ".into(), done: true },
                OwnPrep { text: "   ".into(), done: false },
            ],
        };
        let saved = save(&c, &clean(p).unwrap()).unwrap().unwrap();
        assert_eq!(saved.prep.done, vec!["tested", "water"]);
        assert_eq!(saved.prep.own, vec![OwnPrep { text: "Charge the speaker".into(), done: true }]);

        let mut bad = plan(vec![]);
        bad.prep.done = vec!["finished".into()];
        assert!(clean(bad).is_err());
        let mut many = plan(vec![]);
        many.prep.own = (0..=MAX_OWN_PREP).map(|i| OwnPrep { text: format!("{i}"), done: false }).collect();
        assert!(clean(many).is_err());
    }

    #[test]
    fn prep_keys_match_the_screen() {
        let ts = include_str!("../../src/lib/plan.ts");
        let start = ts.find("export const PREP").expect("PREP in plan.ts");
        let block = &ts[start..start + ts[start..].find("];").unwrap()];
        let keys: Vec<&str> = block.split("key: \"").skip(1).map(|r| &r[..r.find('"').unwrap()]).collect();
        assert_eq!(keys, PREP_KEYS, "plan.ts PREP and plans.rs PREP_KEYS disagree");
    }

    #[test]
    fn an_older_plans_table_is_brought_up_to_date() {
        let dir = std::env::temp_dir().join(format!("fn-plans-old-{}-{}", std::process::id(), rand_suffix()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.db");
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE plans (id INTEGER PRIMARY KEY, title TEXT NOT NULL DEFAULT '', starts_at TEXT NOT NULL,
                 intention TEXT NOT NULL DEFAULT '', setting TEXT NOT NULL DEFAULT '', company TEXT NOT NULL DEFAULT '',
                 limits TEXT NOT NULL DEFAULT '', doses TEXT NOT NULL DEFAULT '[]',
                 created_at TEXT NOT NULL DEFAULT (datetime('now')), updated_at TEXT NOT NULL DEFAULT (datetime('now')));
                 INSERT INTO plans (title, starts_at) VALUES ('old', '2026-12-19T20:00:00Z');",
            )
            .unwrap();
        }
        let c = crate::db::open(&path, None).unwrap();
        let old = &list(&c).unwrap()[0];
        assert_eq!((old.title.as_str(), old.experience_id, old.not_happened), ("old", None, false));
        assert_eq!(old.prep, Prep::default());
        assert!(old.people.is_empty());
        assert_eq!(old.share, PlanShare::default());
    }

    fn who(id: u32, name: &str) -> PlanPerson {
        PlanPerson { id, name: name.into() }
    }

    #[test]
    fn people_tagged_in_a_plan_are_kept_with_it() {
        let c = conn();
        let mut p = plan(vec![]);
        p.people = vec![who(3, "  Sam "), who(5, "Ash"), who(3, "Sam again")];
        let saved = save(&c, &clean(p).unwrap()).unwrap().unwrap();
        // Trimmed, and someone tagged twice is kept once.
        assert_eq!(saved.people, vec![who(3, "Sam"), who(5, "Ash")]);

        // Untagging someone is saved like any other change.
        let mut p = plan(vec![]);
        p.id = Some(saved.id);
        p.people = vec![who(5, "Ash")];
        assert_eq!(save(&c, &clean(p).unwrap()).unwrap().unwrap().people, vec![who(5, "Ash")]);

        // On your own leaves nobody tagged.
        let mut p = plan(vec![]);
        p.id = Some(saved.id);
        p.company = "solo".into();
        p.people = vec![who(5, "Ash")];
        assert!(save(&c, &clean(p).unwrap()).unwrap().unwrap().people.is_empty());
    }

    #[test]
    fn a_tag_sends_a_heads_up_unless_the_person_opts_in_to_more() {
        let c = conn();
        let mut p = plan(vec![PlannedDose { note: "my own note".into(), ..dose("MDMA", Some(100.0), 30) }]);
        p.people = vec![who(3, "Sam")];
        // Amounts on their own mean nothing: they only go with a copy.
        p.share = PlanShare { copy: false, amounts: true };
        let saved = save(&c, &clean(p.clone()).unwrap()).unwrap().unwrap();
        assert_eq!(saved.share, PlanShare::default());
        let heads_up = shared(&saved);
        assert_eq!((heads_up.title.as_str(), heads_up.starts_at.as_str()), ("Saturday", "2026-12-19T20:00:00.000Z"));
        assert!(!heads_up.copy && heads_up.setting.is_empty() && heads_up.doses.is_empty());

        p.id = Some(saved.id);
        p.share = PlanShare { copy: true, amounts: false };
        let saved = save(&c, &clean(p.clone()).unwrap()).unwrap().unwrap();
        let copy = shared(&saved);
        assert_eq!(copy.setting, "Home");
        assert_eq!(copy.doses.len(), 1);
        let d = &copy.doses[0];
        assert_eq!((d.substance_name.as_str(), d.route.as_str(), d.offset_min), ("MDMA", "oral", 30));
        assert_eq!((d.amount, d.unit.as_str(), d.note.as_str()), (None, "", ""));

        p.share = PlanShare { copy: true, amounts: true };
        let saved = save(&c, &clean(p).unwrap()).unwrap().unwrap();
        let d = &shared(&saved).doses[0];
        assert_eq!((d.amount, d.unit.as_str(), d.note.as_str()), (Some(100.0), "mg", ""));
        // Whatever is chosen, the personal parts stay home.
        let json = serde_json::to_string(&shared(&saved)).unwrap();
        for private in ["Rest", "No redose", "my own note", "Sam"] {
            assert!(!json.contains(private), "{private} travelled: {json}");
        }
    }

    #[test]
    fn tagging_refuses_what_it_cant_show() {
        let mut p = plan(vec![]);
        p.people = vec![who(3, "   ")];
        assert!(clean(p).is_err());
        let mut p = plan(vec![]);
        p.people = (0..=MAX_PEOPLE as u32).map(|i| who(i, "x")).collect();
        assert!(clean(p).is_err());
    }

    #[test]
    fn clean_refuses_what_it_cant_store() {
        assert!(clean(PlanIn { starts_at: " ".into(), ..plan(vec![]) }).is_err());
        assert!(clean(PlanIn { company: "crowd".into(), ..plan(vec![]) }).is_err());
        assert!(clean(plan(vec![dose("MDMA", Some(f64::NAN), 0)])).is_err());
        assert!(clean(plan(vec![dose("MDMA", Some(-1.0), 0)])).is_err());
        assert!(clean(plan(vec![dose("MDMA", Some(80.0), OFFSET_MAX + 1)])).is_err());
        assert!(clean(plan((0..=MAX_DOSES).map(|i| dose("Caffeine", None, i as i64)).collect())).is_err());
        // A blank row is dropped, not refused.
        let p = clean(plan(vec![dose("  ", Some(1.0), 0), dose("Caffeine", None, 0)])).unwrap();
        assert_eq!(p.doses.len(), 1);
    }
}
