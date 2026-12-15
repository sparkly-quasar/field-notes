// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Sharing a trip report with someone else on this server, and a sitter handing
//! the record of a sit to the person they sat for (ROADMAP.md, "Planned next:
//! social features", items 1 and 2; owner's decisions, 2026-12-09).
//!
//! ## The rules this module keeps
//!
//! - **One person at a time, with consent, as a copy.** Someone shares with you
//!   only if you said they may ("People can share trip reports with me", its own
//!   consent, separate from tagging). It is one-way: you letting Sam share with
//!   you doesn't let you share with Sam. Saved as pairs of person ids
//!   (`sharing.json`) and nothing else.
//! - **What travels is built from the sender's own journal, by id,** with the
//!   parts they ticked ([`build`]), never from what a request says it was. The
//!   preview is the same [`build`], so it shows exactly what they'll see.
//! - **Doses are left out of a shared report by default** (the screen starts them
//!   unticked) **and ticked in a handoff**, where they're the point and they're
//!   the recipient's own.
//! - **Waiting copies live only in memory,** capped per person ([`MAX_PENDING`]).
//!   A restart drops them. The sender's own journal keeps a line saying what they
//!   sent to whom (`shares_sent`, no content), so after a restart their list can
//!   say "not delivered, send again". The sender can withdraw one until it's
//!   answered.
//! - **The sender learns accepted or declined, nothing more.**
//! - **Accepting a report saves it in `shared_reports`,** a separate table in the
//!   recipient's own journal, never an experience: that's what keeps it out of
//!   Stats, Today and the combination checks by construction. It can be deleted
//!   whenever they like. Declining keeps nothing.
//! - **Accepting a handoff saves a finished experience** in the recipient's own
//!   journal, which is theirs from then on (no expiry). The sitter's notes are
//!   marked as the sitter's. Nothing in the sitter's journal changes.
//!
//! ## Expiry ("self-destruct", owner's request)
//!
//! A shared report can be set to leave the recipient's Field Notes 1, 7 or 30
//! days after they accept it. The recipient sees that before accepting. The
//! recipient's own journal enforces it: reads never return an expired row, and
//! expired rows are deleted whenever the journal is opened and on every read,
//! with `secure_delete` on and the write-ahead log checkpointed after, so the
//! text doesn't linger in free pages ([`purge_expired`]). Backups have every
//! expiring row deleted from the copy before it's written out
//! (`db::backup_to`). It can't stop screenshots, and the screens say so.

use crate::db::{DoseDetail, ExperienceDetail};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Shares waiting for one person, so nobody can fill another's memory.
pub const MAX_PENDING: usize = 20;
/// Answers remembered per sender, until their journal has read them.
const MAX_ANSWERS: usize = 100;
/// The largest report that travels, as JSON. A long write-up fits many times over.
const MAX_BYTES: usize = 256 * 1024;
/// The expiry choices, in days after accepting.
pub const EXPIRY_DAYS: [u32; 3] = [1, 7, 30];

pub const SCHEMA: &str = r#"
-- Trip reports someone else shared with this person (sharing.rs). Never an
-- experience: nothing that reads `experiences` or `doses` can count one.
CREATE TABLE IF NOT EXISTS shared_reports (
    id          INTEGER PRIMARY KEY,
    from_name   TEXT NOT NULL,
    report      TEXT NOT NULL,
    received_at TEXT NOT NULL,
    -- When it leaves this journal (RFC 3339, UTC), or NULL to keep it.
    expires_at  TEXT
);
-- What this person shared or handed off, and what became of it: who to, which
-- entry, when. No content. `share_id` is the server's id for the waiting copy.
CREATE TABLE IF NOT EXISTS shares_sent (
    share_id      INTEGER PRIMARY KEY,
    kind          TEXT NOT NULL,
    experience_id INTEGER NOT NULL REFERENCES experiences(id) ON DELETE CASCADE,
    to_person     INTEGER NOT NULL,
    to_name       TEXT NOT NULL,
    sent_at       TEXT NOT NULL,
    status        TEXT NOT NULL DEFAULT 'waiting',
    expires_days  INTEGER
);
"#;

// ---------- what travels ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A trip report shared to read.
    Report,
    /// A sitter's record, handed to the person sat for.
    Handoff,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::Report => "report",
            Kind::Handoff => "handoff",
        }
    }
}

/// What goes, beyond the title and times. The same choices as a PDF, plus doses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picks {
    /// Intention and setting.
    pub intention: bool,
    pub moments: bool,
    pub writeup: bool,
    pub rating: bool,
    pub doses: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SharedDose {
    pub substance_name: String,
    pub amount: Option<f64>,
    pub unit: String,
    pub route: String,
    pub taken_at: String,
    #[serde(default)]
    pub note: String,
    #[serde(flatten)]
    pub detail: DoseDetail,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SharedMoment {
    pub at: String,
    pub note: String,
    pub mood: String,
    pub intensity: Option<i64>,
}

/// A trip report as it travels. A part left out is `None`, never empty, so the
/// screens can tell "not shared" from "had none".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SharedReport {
    pub title: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    #[serde(default)]
    pub intention: Option<String>,
    #[serde(default)]
    pub setting: Option<String>,
    #[serde(default)]
    pub rating: Option<i64>,
    #[serde(default)]
    pub moments: Option<Vec<SharedMoment>>,
    #[serde(default)]
    pub writeup: Option<String>,
    #[serde(default)]
    pub doses: Option<Vec<SharedDose>>,
}

/// What `kind` sends of `e`, as `picks` say. Refuses an entry that can't go:
/// a report has to be a finished experience of your own, a handoff a finished
/// one you sat for. A handoff never carries the sitter's rating: how it went is
/// for the person to say.
pub fn build(e: &ExperienceDetail, kind: Kind, picks: &Picks) -> Result<SharedReport, String> {
    let x = &e.experience;
    if x.kind != "session" {
        return Err("Only a trip report can be shared.".into());
    }
    if x.ended_at.is_none() {
        return Err("End the trip report first.".into());
    }
    match kind {
        Kind::Report if x.sitting => {
            return Err("This one holds the doses of someone you sat for. Send it to them instead.".into())
        }
        Kind::Handoff if !x.sitting => return Err("Only a trip report kept as a sitter can be handed over.".into()),
        _ => {}
    }
    let text = |s: &str| (!s.trim().is_empty()).then(|| s.trim().to_string());
    let r = SharedReport {
        title: x.title.trim().to_string(),
        started_at: x.started_at.clone(),
        ended_at: x.ended_at.clone(),
        intention: if picks.intention { text(&x.intention) } else { None },
        setting: if picks.intention { text(&x.setting) } else { None },
        rating: if picks.rating && kind == Kind::Report { x.rating } else { None },
        moments: (picks.moments && !e.timeline.is_empty()).then(|| {
            e.timeline
                .iter()
                .map(|m| SharedMoment { at: m.at.clone(), note: m.note.clone(), mood: m.mood.clone(), intensity: m.intensity })
                .collect()
        }),
        writeup: if picks.writeup { text(&x.notes) } else { None },
        doses: (picks.doses && !e.doses.is_empty()).then(|| {
            e.doses
                .iter()
                .map(|d| SharedDose {
                    substance_name: d.substance_name.clone(),
                    amount: d.amount,
                    unit: d.unit.clone(),
                    route: d.route.clone(),
                    taken_at: d.taken_at.clone(),
                    note: d.note.clone(),
                    detail: d.detail.clone(),
                })
                .collect()
        }),
    };
    if serde_json::to_vec(&r).map(|v| v.len()).unwrap_or(usize::MAX) > MAX_BYTES {
        return Err("This is too long to share from Field Notes. Leave the write-up or moments out, or save it as a PDF.".into());
    }
    Ok(r)
}

// ---------- the server's memory ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Waiting,
    Accepted,
    Declined,
}

#[derive(Clone)]
struct Offer {
    id: u64,
    kind: Kind,
    from: u32,
    to: u32,
    experience_id: i64,
    report: SharedReport,
    expires_days: Option<u32>,
    at: u64,
}

struct Answer {
    id: u64,
    from: u32,
    status: Status,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    /// `(a, b)`: a lets b share with them.
    allows: Vec<(u32, u32)>,
}

/// Someone else on this server, as the sharing settings show them.
#[derive(Serialize, Debug, PartialEq)]
pub struct SharePerson {
    pub id: u32,
    pub name: String,
    /// I let them share with me.
    pub you_allow: bool,
    /// They let me share with them: I can send them something.
    pub they_allow: bool,
}

/// Something waiting for me to accept or decline.
#[derive(Serialize, Debug)]
pub struct Incoming {
    pub id: u64,
    pub kind: Kind,
    pub from_name: String,
    pub report: SharedReport,
    /// Days after accepting that it leaves my Field Notes, if the sender chose so.
    pub expires_days: Option<u32>,
    pub at: u64,
}

/// What [`Sharing::take`] hands over for the recipient's journal.
pub struct Accepted {
    pub kind: Kind,
    pub from: u32,
    pub report: SharedReport,
    pub expires_days: Option<u32>,
}

pub struct Sharing {
    file: PathBuf,
    saved: Mutex<Saved>,
    pending: Mutex<Vec<Offer>>,
    answers: Mutex<Vec<Answer>>,
    next: Mutex<u64>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Sharing {
    pub fn load(file: PathBuf) -> Self {
        let saved = std::fs::read_to_string(&file)
            .ok()
            .and_then(|s| serde_json::from_str::<Saved>(&s).ok())
            .unwrap_or_default();
        // Ids outlive a restart in the sender's journal (`shares_sent`), so a new
        // run must never hand out one an earlier run did.
        let seed = now().wrapping_mul(1000);
        Sharing { file, saved: Mutex::new(saved), pending: Mutex::new(vec![]), answers: Mutex::new(vec![]), next: Mutex::new(seed) }
    }

    fn save(&self, s: &Saved) -> Result<(), String> {
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.file).map_err(|e| e.to_string())
    }

    /// `to` has let `from` share with them.
    pub fn may_send(&self, from: u32, to: u32) -> bool {
        from != to && self.saved.lock().unwrap().allows.contains(&(to, from))
    }

    pub fn people(&self, me: u32, everyone: &[(u32, String)]) -> Vec<SharePerson> {
        let s = self.saved.lock().unwrap();
        everyone
            .iter()
            .filter(|(id, _)| *id != me)
            .map(|(id, name)| SharePerson {
                id: *id,
                name: name.clone(),
                you_allow: s.allows.contains(&(me, *id)),
                they_allow: s.allows.contains(&(*id, me)),
            })
            .collect()
    }

    /// Let `other` share with me, or stop. Stopping declines whatever they'd
    /// sent that I hadn't answered.
    pub fn allow(&self, me: u32, other: u32, on: bool, everyone: &[(u32, String)]) -> Result<(), String> {
        if other == me || !everyone.iter().any(|(id, _)| *id == other) {
            return Err("That person isn't on this server.".into());
        }
        let mut s = self.saved.lock().unwrap();
        s.allows.retain(|p| *p != (me, other));
        if on {
            s.allows.push((me, other));
        }
        self.save(&s)?;
        drop(s);
        if !on {
            let dropped: Vec<Offer> = {
                let mut p = self.pending.lock().unwrap();
                let (gone, kept) = p.drain(..).partition(|o| o.from == other && o.to == me);
                *p = kept;
                gone
            };
            for o in dropped {
                self.answered(o.id, o.from, Status::Declined);
            }
        }
        Ok(())
    }

    /// Offer `report`, built from the sender's entry `experience_id`, to `to`.
    /// One of the same kind and entry still waiting for them is replaced, not
    /// doubled. Returns its id, for the sender's journal.
    pub fn send(
        &self,
        from: u32,
        to: u32,
        kind: Kind,
        experience_id: i64,
        report: SharedReport,
        expires_days: Option<u32>,
    ) -> Result<u64, String> {
        if !self.may_send(from, to) {
            return Err("They haven't let you share with them.".into());
        }
        let expires_days = match (kind, expires_days) {
            (Kind::Handoff, _) | (_, None) => None,
            (Kind::Report, Some(d)) if EXPIRY_DAYS.contains(&d) => Some(d),
            _ => return Err("It can disappear after 1 day, 1 week or 30 days.".into()),
        };
        let mut pending = self.pending.lock().unwrap();
        if let Some(o) =
            pending.iter_mut().find(|o| o.from == from && o.to == to && o.kind == kind && o.experience_id == experience_id)
        {
            o.report = report;
            o.expires_days = expires_days;
            o.at = now();
            return Ok(o.id);
        }
        if pending.iter().filter(|o| o.to == to).count() >= MAX_PENDING {
            return Err("They have too many things waiting already. Try again once they've answered some.".into());
        }
        let mut next = self.next.lock().unwrap();
        *next += 1;
        pending.push(Offer { id: *next, kind, from, to, experience_id, report, expires_days, at: now() });
        Ok(*next)
    }

    /// Take back one I sent that hasn't been answered.
    pub fn withdraw(&self, from: u32, id: u64) -> Result<(), String> {
        let mut p = self.pending.lock().unwrap();
        let before = p.len();
        p.retain(|o| !(o.id == id && o.from == from));
        if p.len() == before {
            return Err("It's already been answered, so it can't be taken back.".into());
        }
        Ok(())
    }

    /// My entry was deleted: take back anything of it still waiting.
    pub fn withdraw_experience(&self, from: u32, experience_id: i64) {
        self.pending.lock().unwrap().retain(|o| !(o.from == from && o.experience_id == experience_id));
    }

    /// What's waiting for me, from people I still allow.
    pub fn inbox(&self, me: u32, name: impl Fn(u32) -> Option<String>) -> Vec<Incoming> {
        let p = self.pending.lock().unwrap();
        p.iter()
            .filter(|o| o.to == me && self.may_send(o.from, me))
            .filter_map(|o| {
                Some(Incoming {
                    id: o.id,
                    kind: o.kind,
                    from_name: name(o.from)?,
                    report: o.report.clone(),
                    expires_days: o.expires_days,
                    at: o.at,
                })
            })
            .collect()
    }

    /// Decline one of mine. Nothing is kept.
    pub fn decline(&self, me: u32, id: u64) -> Result<(), String> {
        let o = self.remove(me, id)?;
        self.answered(o.id, o.from, Status::Declined);
        Ok(())
    }

    /// Take one of mine to save in my journal. Call [`Sharing::accepted`] once it's
    /// saved, or [`Sharing::put_back`] if saving failed.
    pub fn take(&self, me: u32, id: u64) -> Result<(Accepted, PutBack), String> {
        let o = self.remove(me, id)?;
        let a = Accepted { kind: o.kind, from: o.from, report: o.report.clone(), expires_days: o.expires_days };
        Ok((a, PutBack(o)))
    }

    pub fn accepted(&self, taken: PutBack) {
        self.answered(taken.0.id, taken.0.from, Status::Accepted);
    }

    pub fn put_back(&self, taken: PutBack) {
        self.pending.lock().unwrap().push(taken.0);
    }

    fn remove(&self, me: u32, id: u64) -> Result<Offer, String> {
        let mut p = self.pending.lock().unwrap();
        let i = p.iter().position(|o| o.id == id && o.to == me).ok_or("That's no longer waiting.")?;
        Ok(p.remove(i))
    }

    fn answered(&self, id: u64, from: u32, status: Status) {
        let mut a = self.answers.lock().unwrap();
        a.retain(|x| x.id != id);
        a.insert(0, Answer { id, from, status });
        let mut per = 0;
        a.retain(|x| {
            if x.from != from {
                return true;
            }
            per += 1;
            per <= MAX_ANSWERS
        });
    }

    /// What became of one I sent, as far as this run of the server knows.
    /// `None`: it doesn't know the id (the server restarted).
    pub fn status(&self, from: u32, id: u64) -> Option<Status> {
        if self.pending.lock().unwrap().iter().any(|o| o.id == id && o.from == from) {
            return Some(Status::Waiting);
        }
        self.answers.lock().unwrap().iter().find(|a| a.id == id && a.from == from).map(|a| a.status)
    }

    /// Someone left the server: forget everything about them.
    pub fn forget(&self, id: u32) {
        let mut s = self.saved.lock().unwrap();
        s.allows.retain(|(a, b)| *a != id && *b != id);
        let _ = self.save(&s);
        drop(s);
        self.pending.lock().unwrap().retain(|o| o.from != id && o.to != id);
        self.answers.lock().unwrap().retain(|a| a.from != id);
    }
}

/// A taken offer, held until the recipient's journal has saved it.
pub struct PutBack(Offer);

// ---------- the journals ----------

/// Now, as stored: RFC 3339 in UTC, to the second, so text order is time order.
pub fn stamp(t: chrono::DateTime<chrono::Utc>) -> String {
    t.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn securely<T>(conn: &Connection, f: impl FnOnce() -> rusqlite::Result<T>) -> rusqlite::Result<T> {
    let before: i64 = conn.query_row("PRAGMA secure_delete", [], |r| r.get(0))?;
    conn.pragma_update(None, "secure_delete", 1)?;
    let out = f();
    let _ = conn.pragma_update(None, "secure_delete", before);
    out
}

/// Delete every shared report past its time, overwriting it in the file and
/// leaving no copy in the write-ahead log. Returns how many went.
pub fn purge_expired(conn: &Connection, now: &str) -> rusqlite::Result<usize> {
    let n = securely(conn, || {
        conn.execute("DELETE FROM shared_reports WHERE expires_at IS NOT NULL AND expires_at <= ?1", [now])
    })?;
    if n > 0 {
        let _ = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    }
    Ok(n)
}

/// A shared report, as kept in the recipient's journal.
#[derive(Serialize, Debug)]
pub struct SharedReportRow {
    pub id: i64,
    pub from_name: String,
    pub report: SharedReport,
    pub received_at: String,
    pub expires_at: Option<String>,
}

fn report_row(r: &rusqlite::Row) -> rusqlite::Result<SharedReportRow> {
    let json: String = r.get("report")?;
    Ok(SharedReportRow {
        id: r.get("id")?,
        from_name: r.get("from_name")?,
        report: serde_json::from_str(&json).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
        })?,
        received_at: r.get("received_at")?,
        expires_at: r.get("expires_at")?,
    })
}

/// Keep a report someone shared, in this journal. `expires_days` counts from now.
pub fn save_report(
    conn: &Connection,
    from_name: &str,
    report: &SharedReport,
    expires_days: Option<u32>,
    now: chrono::DateTime<chrono::Utc>,
) -> rusqlite::Result<SharedReportRow> {
    let expires = expires_days.map(|d| stamp(now + chrono::Duration::days(d as i64)));
    conn.execute(
        "INSERT INTO shared_reports (from_name, report, received_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
        params![from_name, serde_json::to_string(report).unwrap_or_default(), stamp(now), expires],
    )?;
    conn.query_row("SELECT * FROM shared_reports WHERE id = ?1", [conn.last_insert_rowid()], report_row)
}

/// Every report shared with this person that's still theirs to read, newest
/// first. Anything past its time is deleted on the way.
pub fn list_reports(conn: &Connection, now: &str) -> rusqlite::Result<Vec<SharedReportRow>> {
    purge_expired(conn, now)?;
    let mut s = conn.prepare(
        "SELECT * FROM shared_reports WHERE expires_at IS NULL OR expires_at > ?1 ORDER BY received_at DESC, id DESC",
    )?;
    let rows = s.query_map([now], report_row)?.collect();
    rows
}

/// Delete one, leaving nothing of it in the file.
pub fn delete_report(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    securely(conn, || conn.execute("DELETE FROM shared_reports WHERE id = ?1", [id]))?;
    let _ = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    Ok(())
}

/// Save a sitter's record as a finished experience in the recipient's journal,
/// keeping only what `keep` ticks of what arrived, under `title` if they gave
/// one. Their own from now on: not marked as sat-for, so its doses are theirs.
pub fn save_handoff(
    conn: &Connection,
    from_name: &str,
    r: &SharedReport,
    keep: &Picks,
    title: Option<&str>,
) -> rusqlite::Result<i64> {
    let tx = conn.unchecked_transaction()?;
    let title = title.map(str::trim).filter(|t| !t.is_empty()).unwrap_or(&r.title);
    let e = crate::db::create_experience(
        &tx,
        &crate::db::ExperienceInput {
            kind: "session".into(),
            title: title.to_string(),
            intention: if keep.intention { r.intention.clone().unwrap_or_default() } else { String::new() },
            setting: if keep.intention { r.setting.clone().unwrap_or_default() } else { String::new() },
            started_at: r.started_at.clone(),
            sitting: false,
        },
    )?;
    if keep.doses {
        for d in r.doses.iter().flatten() {
            crate::db::log_dose(
                &tx,
                &crate::db::DoseInput {
                    experience_id: e.id,
                    substance_name: d.substance_name.clone(),
                    amount: d.amount,
                    unit: d.unit.clone(),
                    route: d.route.clone(),
                    taken_at: d.taken_at.clone(),
                    note: d.note.clone(),
                    detail: d.detail.clone(),
                },
            )?;
        }
    }
    if keep.moments {
        for m in r.moments.iter().flatten() {
            crate::db::add_timeline_event(
                &tx,
                &crate::db::TimelineInput {
                    experience_id: e.id,
                    at: m.at.clone(),
                    note: m.note.clone(),
                    mood: m.mood.clone(),
                    intensity: m.intensity,
                },
            )?;
        }
    }
    let notes = match r.writeup.as_deref().filter(|_| keep.writeup) {
        Some(w) => format!("{from_name} sat for you and kept this record. Their notes:\n\n{w}"),
        None => format!("{from_name} sat for you and kept this record."),
    };
    let ended = r.ended_at.clone().unwrap_or_else(|| r.started_at.clone());
    crate::db::end_experience(&tx, e.id, &ended, None, &notes)?;
    tx.commit()?;
    Ok(e.id)
}

/// One thing this person sent, as their journal remembers it.
#[derive(Serialize, Debug, PartialEq)]
pub struct SentRow {
    pub id: u64,
    pub kind: Kind,
    pub experience_id: i64,
    pub to: u32,
    pub to_name: String,
    pub sent_at: String,
    /// `waiting`, `accepted`, `declined`, or `not_delivered` (the server
    /// restarted while it waited).
    pub status: String,
    pub expires_days: Option<u32>,
}

/// Remember, in the sender's journal, that `id` went to `to`. Sending again
/// (the same id, refreshed) updates the line.
#[allow(clippy::too_many_arguments)]
pub fn record_sent(
    conn: &Connection,
    id: u64,
    kind: Kind,
    experience_id: i64,
    to: u32,
    to_name: &str,
    expires_days: Option<u32>,
    now: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO shares_sent (share_id, kind, experience_id, to_person, to_name, sent_at, status, expires_days)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'waiting', ?7)
         ON CONFLICT(share_id) DO UPDATE SET sent_at = ?6, status = 'waiting', expires_days = ?7",
        params![id as i64, kind.as_str(), experience_id, to, to_name, now, expires_days],
    )?;
    Ok(())
}

/// What this person sent (of one entry, or all), newest first, with what the
/// server knows now written into their journal. A line the server no longer
/// knows, still waiting, wasn't delivered.
pub fn sent_rows(
    conn: &Connection,
    experience_id: Option<i64>,
    status_of: impl Fn(u64) -> Option<Status>,
) -> rusqlite::Result<Vec<SentRow>> {
    let mut s = conn.prepare(
        "SELECT share_id, kind, experience_id, to_person, to_name, sent_at, status, expires_days FROM shares_sent
         WHERE ?1 IS NULL OR experience_id = ?1 ORDER BY sent_at DESC, share_id DESC",
    )?;
    let mut rows: Vec<SentRow> = s
        .query_map([experience_id], |r| {
            Ok(SentRow {
                id: r.get::<_, i64>(0)? as u64,
                kind: if r.get::<_, String>(1)? == "handoff" { Kind::Handoff } else { Kind::Report },
                experience_id: r.get(2)?,
                to: r.get(3)?,
                to_name: r.get(4)?,
                sent_at: r.get(5)?,
                status: r.get(6)?,
                expires_days: r.get(7)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    for row in rows.iter_mut().filter(|r| r.status == "waiting") {
        let now = match status_of(row.id) {
            Some(Status::Waiting) => continue,
            Some(Status::Accepted) => "accepted",
            Some(Status::Declined) => "declined",
            None => "not_delivered",
        };
        conn.execute("UPDATE shares_sent SET status = ?2 WHERE share_id = ?1", params![row.id as i64, now])?;
        row.status = now.into();
    }
    Ok(rows)
}

/// Forget a line, once it's withdrawn.
pub fn forget_sent(conn: &Connection, id: u64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM shares_sent WHERE share_id = ?1", [id as i64])?;
    Ok(())
}

/// The sender's line for `id`, to check it's theirs before withdrawing.
pub fn sent_exists(conn: &Connection, id: u64) -> rusqlite::Result<bool> {
    Ok(conn.query_row("SELECT 1 FROM shares_sent WHERE share_id = ?1", [id as i64], |_| Ok(())).optional()?.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn fresh(name: &str) -> Sharing {
        let dir = std::env::temp_dir().join(format!("fn-sharing-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Sharing::load(dir.join("sharing.json"))
    }

    fn everyone() -> Vec<(u32, String)> {
        vec![(1, "Owner".into()), (2, "Sam".into()), (3, "Kit".into())]
    }

    fn name(id: u32) -> Option<String> {
        everyone().into_iter().find(|(i, _)| *i == id).map(|(_, n)| n)
    }

    fn report(title: &str) -> SharedReport {
        SharedReport {
            title: title.into(),
            started_at: "2026-12-01T20:00:00Z".into(),
            ended_at: Some("2026-12-02T02:00:00Z".into()),
            intention: None,
            setting: None,
            rating: None,
            moments: None,
            writeup: Some("It was a lot.".into()),
            doses: None,
        }
    }

    fn journal(name: &str) -> (Connection, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("fn-sharing-db-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.db");
        (db::open(&path, None).unwrap(), path)
    }

    /// A finished trip report with a dose, a moment, a write-up and a rating.
    fn entry(c: &Connection, sitting: bool) -> ExperienceDetail {
        let e = db::create_experience(
            c,
            &serde_json::from_value(serde_json::json!({
                "title": "Forest", "intention": "Rest", "setting": "Cabin",
                "started_at": "2026-12-01T20:00:00Z", "sitting": sitting
            }))
            .unwrap(),
        )
        .unwrap();
        db::log_dose(
            c,
            &db::DoseInput {
                experience_id: e.id,
                substance_name: "psilocybin mushrooms".into(),
                amount: Some(2.0),
                unit: "g".into(),
                route: "oral".into(),
                taken_at: "2026-12-01T20:05:00Z".into(),
                note: "with tea".into(),
                detail: Default::default(),
            },
        )
        .unwrap();
        db::add_timeline_event(
            c,
            &db::TimelineInput {
                experience_id: e.id,
                at: "2026-12-01T21:00:00Z".into(),
                note: "Talked about Alex".into(),
                mood: "calm".into(),
                intensity: Some(6),
            },
        )
        .unwrap();
        db::end_experience(c, e.id, "2026-12-02T02:00:00Z", Some(8), "Grateful.").unwrap();
        db::get_experience(c, e.id).unwrap()
    }

    #[test]
    fn sharing_is_one_way_consent() {
        let s = fresh("consent");
        let all = everyone();
        assert!(s.send(1, 2, Kind::Report, 7, report("a"), None).is_err());
        s.allow(1, 2, true, &all).unwrap();
        assert!(s.send(1, 2, Kind::Report, 7, report("a"), None).is_err(), "I allowing Sam doesn't let me send to Sam");
        assert!(s.send(2, 1, Kind::Report, 7, report("a"), None).is_ok(), "it lets Sam send to me");
        let me = s.people(1, &all);
        assert_eq!(me.iter().find(|p| p.id == 2).map(|p| (p.you_allow, p.they_allow)), Some((true, false)));
        assert!(s.allow(1, 1, true, &all).is_err());
        assert!(s.allow(1, 9, true, &all).is_err());
    }

    #[test]
    fn an_offer_reaches_only_its_recipient_and_the_sender_learns_only_the_answer() {
        let s = fresh("flow");
        s.allow(2, 1, true, &everyone()).unwrap();
        let id = s.send(1, 2, Kind::Report, 7, report("a"), Some(7)).unwrap();
        assert!(s.inbox(3, name).is_empty() && s.inbox(1, name).is_empty());
        let inbox = s.inbox(2, name);
        assert_eq!((inbox.len(), inbox[0].from_name.as_str(), inbox[0].expires_days), (1, "Owner", Some(7)));
        assert_eq!(s.status(1, id), Some(Status::Waiting));
        assert_eq!(s.status(3, id), None, "only the sender can ask");
        assert!(s.take(3, id).is_err() && s.decline(1, id).is_err(), "only Sam can answer");
        let (a, held) = s.take(2, id).unwrap();
        assert_eq!(a.report, report("a"));
        s.put_back(held);
        assert_eq!(s.inbox(2, name).len(), 1, "a failed save leaves it waiting");
        let (_, held) = s.take(2, id).unwrap();
        s.accepted(held);
        assert!(s.inbox(2, name).is_empty());
        assert_eq!(s.status(1, id), Some(Status::Accepted));
        assert!(s.decline(2, id).is_err(), "answered once");
    }

    #[test]
    fn sending_again_refreshes_and_withdrawing_takes_it_back() {
        let s = fresh("refresh");
        s.allow(2, 1, true, &everyone()).unwrap();
        let a = s.send(1, 2, Kind::Report, 7, report("first"), None).unwrap();
        let b = s.send(1, 2, Kind::Report, 7, report("second"), Some(1)).unwrap();
        assert_eq!(a, b);
        let inbox = s.inbox(2, name);
        assert_eq!((inbox.len(), inbox[0].report.title.as_str(), inbox[0].expires_days), (1, "second", Some(1)));
        // A handoff of the same entry is a different thing.
        assert_ne!(s.send(1, 2, Kind::Handoff, 7, report("h"), Some(7)).unwrap(), a);
        assert_eq!(s.inbox(2, name).iter().find(|i| i.kind == Kind::Handoff).unwrap().expires_days, None, "a handoff never expires");
        assert!(s.withdraw(3, a).is_err(), "not Kit's to withdraw");
        s.withdraw(1, a).unwrap();
        assert_eq!(s.inbox(2, name).len(), 1);
        assert!(s.withdraw(1, a).is_err());
        s.withdraw_experience(1, 7);
        assert!(s.inbox(2, name).is_empty());
        assert!(s.send(1, 2, Kind::Report, 7, report("a"), Some(3)).is_err(), "only 1, 7 or 30 days");
    }

    #[test]
    fn stopping_consent_declines_what_was_waiting_and_caps_hold() {
        let s = fresh("stop");
        let all = everyone();
        s.allow(2, 1, true, &all).unwrap();
        let id = s.send(1, 2, Kind::Report, 7, report("a"), None).unwrap();
        s.allow(2, 1, false, &all).unwrap();
        assert!(s.inbox(2, name).is_empty());
        assert_eq!(s.status(1, id), Some(Status::Declined));
        s.allow(2, 1, true, &all).unwrap();
        for e in 0..MAX_PENDING as i64 {
            s.send(1, 2, Kind::Report, 100 + e, report("a"), None).unwrap();
        }
        assert!(s.send(1, 2, Kind::Report, 999, report("a"), None).is_err());
        s.forget(2);
        assert!(s.inbox(2, name).is_empty() && !s.may_send(1, 2));
    }

    #[test]
    fn nothing_shared_is_written_to_the_servers_disk() {
        let s = fresh("disk");
        s.allow(2, 1, true, &everyone()).unwrap();
        s.send(1, 2, Kind::Report, 7, report("Forest"), None).unwrap();
        let on_disk = std::fs::read_to_string(&s.file).unwrap();
        assert!(!on_disk.contains("Forest") && !on_disk.contains("lot"), "{on_disk}");
        let again = Sharing::load(s.file.clone());
        assert!(again.may_send(1, 2) && again.inbox(2, name).is_empty());
    }

    #[test]
    fn only_what_was_ticked_travels() {
        let (c, _) = journal("build");
        let e = entry(&c, false);
        let none = build(&e, Kind::Report, &Picks::default()).unwrap();
        assert_eq!((none.title.as_str(), none.ended_at.is_some()), ("Forest", true));
        assert!(none.intention.is_none() && none.moments.is_none() && none.writeup.is_none());
        assert!(none.rating.is_none() && none.doses.is_none(), "doses only when ticked");
        let all = Picks { intention: true, moments: true, writeup: true, rating: true, doses: true };
        let r = build(&e, Kind::Report, &all).unwrap();
        assert_eq!(r.doses.as_ref().unwrap()[0].note, "with tea");
        assert_eq!((r.rating, r.setting.as_deref()), (Some(8), Some("Cabin")));
        assert_eq!(r.moments.unwrap()[0].note, "Talked about Alex");
        // A sit is handed over, never shared on; a handoff carries no rating.
        assert!(build(&e, Kind::Handoff, &all).is_err());
        let sat = entry(&c, true);
        assert!(build(&sat, Kind::Report, &all).is_err());
        assert_eq!(build(&sat, Kind::Handoff, &all).unwrap().rating, None);
        // Only once it's finished.
        let live = db::create_experience(&c, &serde_json::from_value(serde_json::json!({ "started_at": "2026-12-03T20:00:00Z" })).unwrap()).unwrap();
        assert!(build(&db::get_experience(&c, live.id).unwrap(), Kind::Report, &all).is_err());
    }

    #[test]
    fn a_shared_report_is_never_an_experience_and_expires_by_itself() {
        let (c, _) = journal("expiry");
        let now = chrono::DateTime::parse_from_rfc3339("2026-12-15T12:00:00Z").unwrap().with_timezone(&chrono::Utc);
        let kept = save_report(&c, "Sam", &report("Kept"), None, now).unwrap();
        let brief = save_report(&c, "Sam", &report("Brief"), Some(1), now).unwrap();
        assert_eq!(brief.expires_at.as_deref(), Some("2026-12-16T12:00:00Z"));
        assert!(db::list_experiences(&c).unwrap().is_empty(), "not in the journal's entries");
        assert!(db::usage_by_substance(&c).unwrap().is_empty());
        assert_eq!(list_reports(&c, "2026-12-16T11:59:59Z").unwrap().len(), 2);
        let later = list_reports(&c, "2026-12-16T12:00:00Z").unwrap();
        assert_eq!(later.iter().map(|r| r.id).collect::<Vec<_>>(), [kept.id]);
        let left: i64 = c.query_row("SELECT COUNT(*) FROM shared_reports", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 1, "deleted, not just hidden");
        delete_report(&c, kept.id).unwrap();
        assert!(list_reports(&c, "2026-12-16T12:00:00Z").unwrap().is_empty());
    }

    #[test]
    fn an_expired_report_leaves_nothing_readable_in_the_file() {
        let (c, path) = journal("bytes");
        let now = chrono::DateTime::parse_from_rfc3339("2026-12-15T12:00:00Z").unwrap().with_timezone(&chrono::Utc);
        let mut r = report("Brief");
        r.writeup = Some("zebracrossingmarker ".repeat(50));
        save_report(&c, "Sam", &r, Some(1), now).unwrap();
        purge_expired(&c, "2027-01-01T00:00:00Z").unwrap();
        drop(c);
        let mut bytes = std::fs::read(&path).unwrap();
        bytes.extend(std::fs::read(path.with_extension("db-wal")).unwrap_or_default());
        assert!(!bytes.windows(19).any(|w| w == b"zebracrossingmarker"), "the text lingers in the file");
    }

    #[test]
    fn a_backup_leaves_expiring_reports_out() {
        let (c, path) = journal("backup");
        let now = chrono::Utc::now();
        let mut r = report("Brief");
        r.writeup = Some("zebracrossingmarker ".repeat(50));
        save_report(&c, "Sam", &r, Some(30), now).unwrap();
        save_report(&c, "Sam", &report("Kept"), None, now).unwrap();
        let dest = path.with_file_name("backup.db");
        db::backup_to(&c, &dest).unwrap();
        assert_eq!(list_reports(&c, &stamp(now)).unwrap().len(), 2, "the journal itself keeps both");
        let bytes = std::fs::read(&dest).unwrap();
        assert!(!bytes.windows(19).any(|w| w == b"zebracrossingmarker"), "the expiring report is in the backup");
        let b = db::open(&dest, None).unwrap();
        let titles: Vec<String> = list_reports(&b, &stamp(now)).unwrap().into_iter().map(|r| r.report.title).collect();
        assert_eq!(titles, ["Kept"]);
    }

    #[test]
    fn a_handoff_becomes_the_recipients_own_finished_experience() {
        let (sitter, _) = journal("handoff-sitter");
        let sat = entry(&sitter, true);
        let all = Picks { intention: true, moments: true, writeup: true, rating: true, doses: true };
        let r = build(&sat, Kind::Handoff, &all).unwrap();
        let (c, _) = journal("handoff-them");
        let keep = Picks { moments: false, ..all };
        let id = save_handoff(&c, "Sam", &r, &keep, Some("  My forest day ")).unwrap();
        let e = db::get_experience(&c, id).unwrap();
        assert_eq!(e.experience.title, "My forest day");
        assert!(!e.experience.sitting, "their own doses now");
        assert_eq!(e.experience.ended_at.as_deref(), Some("2026-12-02T02:00:00Z"));
        assert_eq!(e.experience.rating, None);
        assert_eq!((e.doses.len(), e.timeline.len()), (1, 0));
        assert!(e.experience.notes.starts_with("Sam sat for you") && e.experience.notes.ends_with("Grateful."));
        assert_eq!(db::usage_by_substance(&c).unwrap().len(), 1, "counted as theirs");
        // The sitter's journal is as it was.
        assert_eq!(db::get_experience(&sitter, sat.experience.id).unwrap().doses.len(), 1);
    }

    #[test]
    fn the_senders_list_says_when_a_restart_lost_one() {
        let (c, _) = journal("sent");
        let e = entry(&c, false);
        let id = e.experience.id;
        record_sent(&c, 11, Kind::Report, id, 2, "Sam", Some(7), "2026-12-15T10:00:00Z").unwrap();
        record_sent(&c, 12, Kind::Report, id, 3, "Kit", None, "2026-12-15T11:00:00Z").unwrap();
        record_sent(&c, 13, Kind::Report, id, 3, "Kit", None, "2026-12-15T12:00:00Z").unwrap();
        let rows = sent_rows(&c, Some(id), |sid| match sid {
            11 => Some(Status::Accepted),
            12 => None,
            _ => Some(Status::Waiting),
        })
        .unwrap();
        let st: Vec<(u64, &str)> = rows.iter().map(|r| (r.id, r.status.as_str())).collect();
        assert_eq!(st, [(13, "waiting"), (12, "not_delivered"), (11, "accepted")]);
        // Written down: a later read doesn't need the server to remember.
        let again = sent_rows(&c, None, |_| None).unwrap();
        assert_eq!(again.iter().find(|r| r.id == 11).unwrap().status, "accepted");
        forget_sent(&c, 13).unwrap();
        assert!(!sent_exists(&c, 13).unwrap());
        db::delete_experience(&c, id).unwrap();
        assert!(sent_rows(&c, None, |_| None).unwrap().is_empty(), "gone with the entry");
    }
}
