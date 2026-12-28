// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Insights: the one part of the Insights card that needs the interaction
//! checker. Everything else on the card is worked out on the viewer's side from
//! what [`crate::stats::usage_stats`] already returns (`src/lib/insights.ts`).
//!
//! **Overlaps across entries.** An entry's own warnings only ever compare the
//! doses inside it, so a G dose logged at 9pm and a drink logged as a separate
//! entry at 10pm are never checked against each other. Here every pair of doses
//! of two different substances in the last [`WINDOW_DAYS`] days, wherever they
//! were logged, goes through the same timed check an entry uses
//! ([`db::timed_warnings`]): each dose active for the reference's total duration
//! plus the checker's margin, softened when one had peaked. What survives as
//! danger or caution is reported; a note isn't.
//!
//! Like the rest of Stats this reads numbers only: substances, routes and times.
//! Nothing written in an entry is read. It's descriptive: what the checker would
//! have said, and when, never an alert.

use crate::db;
use crate::stats::parse_ts;
use chrono::{DateTime, Duration, Utc};
use field_notes_core::check::{active_minutes, TimedDose, OVERLAP_MARGIN_MIN, UNKNOWN_DURATION_MIN};
use field_notes_core::check::Reference;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;

/// How far back overlaps are looked for, whatever range Stats is showing.
pub const WINDOW_DAYS: i64 = 28;

/// Two doses further apart than this are never checked, however long the
/// reference says either lasts: past it a pair isn't a combination anyone means.
const MAX_APART_MIN: f64 = 36.0 * 60.0;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Overlap {
    /// The two substances, as Stats names them, in alphabetical order.
    pub a: String,
    pub b: String,
    /// "danger" or "caution", as the checker graded it at that time.
    pub severity: String,
    /// The checker's own words for the pair.
    pub message: String,
    /// When the later of the two doses was taken, as stored. Grouping into days
    /// is the viewer's (time zones), like every other date in Stats.
    pub at: String,
    /// The entries the two doses are in: one id when they share an entry.
    pub experience_ids: Vec<i64>,
}

struct Dose {
    name: String,
    route: String,
    at: DateTime<Utc>,
    taken_at: String,
    experience_id: i64,
    /// When it stops counting as active, margin included.
    until: DateTime<Utc>,
}

/// Every time in the last [`WINDOW_DAYS`] days before `now` that two
/// substances the checker warns about were active together, oldest first.
pub fn overlaps(conn: &Connection, now: DateTime<Utc>) -> rusqlite::Result<Vec<Overlap>> {
    let names = db::name_index(conn)?;
    let since = now - Duration::days(WINDOW_DAYS);
    let mut stmt = conn.prepare(
        "SELECT d.substance_name, s.name, d.route, d.taken_at, d.experience_id
         FROM doses d JOIN experiences e ON e.id = d.experience_id
         LEFT JOIN substances s ON s.id = d.substance_id
         WHERE e.kind = 'session' AND e.sitting = 0",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<String>>(2)?.unwrap_or_default(),
            r.get::<_, String>(3)?,
            r.get::<_, i64>(4)?,
        ))
    })?;
    let reference = db::DbRef(conn);
    let mut lasts: HashMap<(String, String), f64> = HashMap::new();
    let mut doses: Vec<Dose> = Vec::new();
    for row in rows {
        let (logged, catalogue, route, taken_at, experience_id) = row?;
        let Some(at) = parse_ts(&taken_at) else { continue };
        if at < since || at > now {
            continue;
        }
        let name = catalogue.unwrap_or_else(|| names.canonical(&logged).unwrap_or(logged));
        let mins = *lasts.entry((name.to_lowercase(), route.to_lowercase())).or_insert_with(|| {
            reference.lookup(&name).and_then(|i| active_minutes(&i, &route)).unwrap_or(UNKNOWN_DURATION_MIN)
        });
        let until = at + Duration::minutes((mins + OVERLAP_MARGIN_MIN).round() as i64);
        doses.push(Dose { name, route, at, taken_at, experience_id, until });
    }
    doses.sort_by_key(|d| d.at);

    let mut out = Vec::new();
    for (i, x) in doses.iter().enumerate() {
        for y in &doses[i + 1..] {
            if (y.at - x.at).num_minutes() as f64 > MAX_APART_MIN {
                break;
            }
            // y is never earlier than x, so they meet when y starts before x ends.
            if y.at > x.until || x.name.eq_ignore_ascii_case(&y.name) {
                continue;
            }
            let pair = [timed(x), timed(y)];
            for w in db::timed_warnings(conn, &pair) {
                if w.severity != "danger" && w.severity != "caution" {
                    continue;
                }
                let (a, b) = if w.a.to_lowercase() <= w.b.to_lowercase() { (w.a, w.b) } else { (w.b, w.a) };
                let mut experience_ids = vec![x.experience_id];
                if y.experience_id != x.experience_id {
                    experience_ids.push(y.experience_id);
                }
                out.push(Overlap {
                    a,
                    b,
                    severity: w.severity.to_string(),
                    message: w.message,
                    at: y.taken_at.clone(),
                    experience_ids,
                });
            }
        }
    }
    Ok(out)
}

fn timed(d: &Dose) -> TimedDose {
    TimedDose { name: d.name.clone(), route: d.route.clone(), at_min: Some(d.at.timestamp() as f64 / 60.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, TimeZone};
    use rusqlite::params;

    fn journal() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(db::schema_for_tests()).unwrap();
        c
    }

    fn now() -> DateTime<Utc> {
        Local.with_ymd_and_hms(2026, 9, 30, 12, 0, 0).unwrap().with_timezone(&Utc)
    }

    /// A dose `hours` hours before now, in an entry of its own.
    fn take(c: &Connection, name: &str, hours: i64) -> i64 {
        let at = (now() - Duration::hours(hours)).to_rfc3339();
        c.execute("INSERT INTO experiences (kind, title, started_at) VALUES ('session', '', ?1)", [&at]).unwrap();
        let id = c.last_insert_rowid();
        c.execute(
            "INSERT INTO doses (experience_id, substance_name, amount, unit, taken_at) VALUES (?1, ?2, 1, 'ml', ?3)",
            params![id, name, at],
        )
        .unwrap();
        id
    }

    #[test]
    fn ghb_and_an_opioid_in_separate_entries_are_found() {
        let c = journal();
        let g = take(&c, "GHB", 5);
        let opioid = take(&c, "Morphine", 4);
        let found = overlaps(&c, now()).unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].severity, "danger");
        assert_eq!(found[0].experience_ids, vec![g, opioid]);
    }

    #[test]
    fn far_apart_the_same_substance_or_too_long_ago_are_not() {
        let c = journal();
        // Two days apart.
        take(&c, "GHB", 60);
        take(&c, "Morphine", 10);
        // A redose of one substance.
        take(&c, "GHB", 58);
        // Outside the window.
        take(&c, "GHB", 24 * 30);
        take(&c, "Morphine", 24 * 30 - 1);
        assert!(overlaps(&c, now()).unwrap().is_empty());
    }

    #[test]
    fn sitting_for_someone_is_not_counted() {
        let c = journal();
        let g = take(&c, "GHB", 5);
        take(&c, "Morphine", 4);
        c.execute("UPDATE experiences SET sitting = 1 WHERE id = ?1", [g]).unwrap();
        assert!(overlaps(&c, now()).unwrap().is_empty());
    }
}
