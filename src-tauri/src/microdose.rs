// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Microdose programs (owner's design, 2026-12-01; ROADMAP "Microdose program").
//!
//! A plan the person sets for themselves: a substance and amount, a schedule
//! (Fadiman, Stamets, every other day, set weekdays, or as they go), how many
//! weeks, an optional week of check-ins before the first dose, and a break
//! after. Each day of it they can check in: a few 1-to-5 ratings, their own
//! items, and every two weeks the WHO-5.
//!
//! This file only stores the plan and the check-ins, and gathers the doses of
//! that substance around it. Which day is a dose day, what was kept to, and
//! how dose days compare with off days are worked out on the viewer's own
//! calendar, in `src/lib/mdprogram.ts`, as Stats does: the phone and the
//! computer serving it need not share a time zone.

use crate::db;
use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The schedules a program can follow (`SCHEDULES` in mdprogram.ts).
pub const SCHEDULES: &[&str] = &["fadiman", "stamets", "alternate", "weekdays", "open"];

/// The quick daily ratings everyone gets (`DAILY_ITEMS` in mdprogram.ts). The
/// person's own items are added to these.
pub const DAILY_ITEMS: &[&str] = &["mood", "energy", "focus", "calm", "sleep"];

/// At most this many items of their own, each this long.
const MAX_OWN_ITEMS: usize = 5;
const MAX_ITEM_LEN: usize = 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Program {
    pub id: i64,
    pub substance: String,
    pub amount: Option<f64>,
    pub unit: String,
    pub schedule: String,
    /// For `weekdays`: ISO weekdays, Monday 1 to Sunday 7.
    pub weekdays: Vec<u8>,
    /// The first dose day, as a local date.
    pub start_date: String,
    pub weeks: i64,
    /// Days of check-ins before the first dose (0 or 7).
    pub baseline_days: i64,
    /// Weeks of break after the last week.
    pub break_weeks: i64,
    pub intention: String,
    pub own_items: Vec<String>,
    pub reflection: String,
    /// The day the person stopped early, if they did.
    pub ended_on: Option<String>,
    pub created_at: String,
}

/// What the setup form sends.
#[derive(Debug, Clone, Deserialize)]
pub struct NewProgram {
    pub substance: String,
    pub amount: Option<f64>,
    #[serde(default)]
    pub unit: String,
    pub schedule: String,
    #[serde(default)]
    pub weekdays: Vec<u8>,
    pub start_date: String,
    pub weeks: i64,
    #[serde(default)]
    pub baseline_days: i64,
    #[serde(default)]
    pub break_weeks: i64,
    #[serde(default)]
    pub intention: String,
    #[serde(default)]
    pub own_items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Checkin {
    pub day: String,
    /// Item → 1 to 5.
    pub ratings: BTreeMap<String, i64>,
    /// The WHO-5, when it was asked that day: five answers, 0 to 5 each.
    pub who5: Option<Vec<i64>>,
    pub note: String,
}

/// A dose of the program's substance, logged in the journal.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProgramDose {
    pub dose_id: i64,
    pub experience_id: i64,
    pub taken_at: String,
    pub amount: Option<f64>,
    pub unit: String,
    pub detail: db::DoseDetail,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProgramView {
    pub program: Program,
    pub checkins: Vec<Checkin>,
    pub doses: Vec<ProgramDose>,
}

fn date(s: &str, what: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").map_err(|_| format!("{what} is a date like 2026-12-01."))
}

/// What's wrong with a new program, if anything.
pub fn validate(p: &NewProgram) -> Result<(), String> {
    if p.substance.trim().is_empty() {
        return Err("Say what the program is for.".into());
    }
    if !SCHEDULES.contains(&p.schedule.as_str()) {
        return Err(format!("A schedule is one of: {}.", SCHEDULES.join(", ")));
    }
    if p.schedule == "weekdays" && (p.weekdays.is_empty() || p.weekdays.iter().any(|d| !(1..=7).contains(d))) {
        return Err("Pick the days of the week to dose on.".into());
    }
    date(&p.start_date, "The first dose day")?;
    if !(1..=26).contains(&p.weeks) {
        return Err("A program is 1 to 26 weeks long.".into());
    }
    if ![0, 7].contains(&p.baseline_days) {
        return Err("The check-ins before the first dose are a week, or none.".into());
    }
    if !(0..=12).contains(&p.break_weeks) {
        return Err("A break is 0 to 12 weeks.".into());
    }
    if p.amount.is_some_and(|a| !a.is_finite() || a <= 0.0) {
        return Err("The amount is more than nothing, or left out.".into());
    }
    let own: Vec<&String> = p.own_items.iter().filter(|i| !i.trim().is_empty()).collect();
    if own.len() > MAX_OWN_ITEMS {
        return Err(format!("Up to {MAX_OWN_ITEMS} items of your own."));
    }
    if own.iter().any(|i| i.trim().chars().count() > MAX_ITEM_LEN) {
        return Err(format!("Keep each of your own items under {MAX_ITEM_LEN} characters."));
    }
    Ok(())
}

pub fn create(conn: &Connection, p: &NewProgram) -> Result<i64, String> {
    validate(p)?;
    let mut days = p.weekdays.clone();
    days.sort_unstable();
    days.dedup();
    let weekdays = days.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(",");
    let own: Vec<String> = p.own_items.iter().map(|i| i.trim().to_string()).filter(|i| !i.is_empty()).collect();
    conn.execute(
        "INSERT INTO md_programs (substance, amount, unit, schedule, weekdays, start_date, weeks,
                                  baseline_days, break_weeks, intention, own_items)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            p.substance.trim(),
            p.amount,
            p.unit.trim(),
            p.schedule,
            if p.schedule == "weekdays" { weekdays } else { String::new() },
            p.start_date.trim(),
            p.weeks,
            p.baseline_days,
            p.break_weeks,
            p.intention.trim(),
            serde_json::to_string(&own).expect("items serialise"),
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Program> {
    let weekdays: String = r.get(5)?;
    let own: String = r.get(11)?;
    Ok(Program {
        id: r.get(0)?,
        substance: r.get(1)?,
        amount: r.get(2)?,
        unit: r.get(3)?,
        schedule: r.get(4)?,
        weekdays: weekdays.split(',').filter_map(|d| d.trim().parse().ok()).collect(),
        start_date: r.get(6)?,
        weeks: r.get(7)?,
        baseline_days: r.get(8)?,
        break_weeks: r.get(9)?,
        intention: r.get(10)?,
        own_items: serde_json::from_str(&own).unwrap_or_default(),
        reflection: r.get(12)?,
        ended_on: r.get(13)?,
        created_at: r.get(14)?,
    })
}

const COLUMNS: &str = "id, substance, amount, unit, schedule, weekdays, start_date, weeks, baseline_days,
                       break_weeks, intention, own_items, reflection, ended_on, created_at";

/// Every program, the latest first.
pub fn list(conn: &Connection) -> rusqlite::Result<Vec<Program>> {
    let mut stmt = conn.prepare(&format!("SELECT {COLUMNS} FROM md_programs ORDER BY start_date DESC, id DESC"))?;
    let rows = stmt.query_map([], row)?.collect();
    rows
}

pub fn get(conn: &Connection, id: i64) -> rusqlite::Result<Option<Program>> {
    conn.query_row(&format!("SELECT {COLUMNS} FROM md_programs WHERE id = ?1"), [id], row).optional()
}

pub fn checkins(conn: &Connection, id: i64) -> rusqlite::Result<Vec<Checkin>> {
    let mut stmt = conn.prepare("SELECT day, ratings, who5, note FROM md_checkins WHERE program_id = ?1 ORDER BY day")?;
    let rows = stmt
        .query_map([id], |r| {
            let ratings: String = r.get(1)?;
            let who5: Option<String> = r.get(2)?;
            Ok(Checkin {
                day: r.get(0)?,
                ratings: serde_json::from_str(&ratings).unwrap_or_default(),
                who5: who5.and_then(|w| serde_json::from_str(&w).ok()),
                note: r.get(3)?,
            })
        })?
        .collect();
    rows
}

/// The program, its check-ins, and every dose of its substance (by the name it
/// means, so "shrooms" counts for "Psilocybin Mushrooms") from a day before the
/// baseline to a day after the break: the viewer's calendar decides which day
/// each falls on.
pub fn view(conn: &Connection, id: i64) -> Result<Option<ProgramView>, String> {
    let Some(program) = get(conn, id).map_err(|e| e.to_string())? else { return Ok(None) };
    let start = date(&program.start_date, "The first dose day")?;
    let from = start - chrono::Days::new(program.baseline_days as u64 + 1);
    let to = start + chrono::Days::new(((program.weeks + program.break_weeks) * 7 + 1) as u64);
    let key = db::substance_key(conn, &program.substance).map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT d.id, d.experience_id, d.taken_at, d.amount, d.unit, d.substance_name,
                    d.form, d.per_unit, d.per_unit_unit, d.unit_label, d.estimate, d.estimate_unit
             FROM doses d JOIN experiences e ON e.id = d.experience_id
             WHERE e.sitting = 0 AND substr(d.taken_at, 1, 10) BETWEEN ?1 AND ?2
             ORDER BY d.taken_at",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<(ProgramDose, String)> = stmt
        .query_map(params![from.to_string(), to.to_string()], |r| {
            Ok((
                ProgramDose {
                    dose_id: r.get(0)?,
                    experience_id: r.get(1)?,
                    taken_at: r.get(2)?,
                    amount: r.get(3)?,
                    unit: r.get(4)?,
                    detail: db::DoseDetail {
                        form: r.get(6)?,
                        per_unit: r.get(7)?,
                        per_unit_unit: r.get(8)?,
                        unit_label: r.get(9)?,
                        estimate: r.get(10)?,
                        estimate_unit: r.get(11)?,
                    },
                },
                r.get(5)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    let mut doses = Vec::new();
    for (d, name) in rows {
        if db::substance_key(conn, &name).map_err(|e| e.to_string())? == key {
            doses.push(d);
        }
    }
    Ok(Some(ProgramView { checkins: checkins(conn, id).map_err(|e| e.to_string())?, program, doses }))
}

/// Save a day's check-in, replacing that day's if there was one. Ratings are
/// 1 to 5, for the daily items or the program's own; the WHO-5 is five
/// answers, 0 to 5.
pub fn log_checkin(
    conn: &Connection,
    id: i64,
    day: &str,
    ratings: &BTreeMap<String, i64>,
    who5: Option<&[i64]>,
    note: &str,
) -> Result<(), String> {
    let program = get(conn, id).map_err(|e| e.to_string())?.ok_or("That program isn't in this journal.")?;
    date(day, "A check-in's day")?;
    for (item, v) in ratings {
        if !DAILY_ITEMS.contains(&item.as_str()) && !program.own_items.contains(item) {
            return Err(format!("“{item}” isn't one of this program's check-in items."));
        }
        if !(1..=5).contains(v) {
            return Err("Each rating is 1 to 5.".into());
        }
    }
    if let Some(w) = who5 {
        if w.len() != 5 || w.iter().any(|a| !(0..=5).contains(a)) {
            return Err("The WHO-5 is five answers, each 0 to 5.".into());
        }
    }
    if ratings.is_empty() && who5.is_none() && note.trim().is_empty() {
        return Err("Nothing to save yet.".into());
    }
    conn.execute(
        "INSERT INTO md_checkins (program_id, day, ratings, who5, note) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (program_id, day) DO UPDATE SET
             ratings = excluded.ratings, who5 = COALESCE(excluded.who5, md_checkins.who5),
             note = excluded.note, logged_at = datetime('now')",
        params![
            id,
            day.trim(),
            serde_json::to_string(ratings).expect("ratings serialise"),
            who5.map(|w| serde_json::to_string(w).expect("answers serialise")),
            note.trim(),
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Stop a program early on `day`, or take that back with `None`.
pub fn end(conn: &Connection, id: i64, day: Option<&str>) -> Result<(), String> {
    if let Some(d) = day {
        date(d, "The day it ended")?;
    }
    let n = conn
        .execute("UPDATE md_programs SET ended_on = ?2 WHERE id = ?1", params![id, day.map(str::trim)])
        .map_err(|e| e.to_string())?;
    if n == 0 { Err("That program isn't in this journal.".into()) } else { Ok(()) }
}

/// What the person makes of it, at the end or along the way.
pub fn set_reflection(conn: &Connection, id: i64, text: &str) -> Result<(), String> {
    let n = conn
        .execute("UPDATE md_programs SET reflection = ?2 WHERE id = ?1", params![id, text.trim()])
        .map_err(|e| e.to_string())?;
    if n == 0 { Err("That program isn't in this journal.".into()) } else { Ok(()) }
}

/// Delete a program and its check-ins. The doses stay in the journal.
pub fn delete(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM md_checkins WHERE program_id = ?1", [id])?;
    conn.execute("DELETE FROM md_programs WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn journal() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        c.execute_batch(db::schema_for_tests()).unwrap();
        c
    }

    fn fadiman() -> NewProgram {
        NewProgram {
            substance: "Psilocybin Mushrooms".into(),
            amount: Some(0.15),
            unit: "g".into(),
            schedule: "fadiman".into(),
            weekdays: vec![],
            start_date: "2026-12-07".into(),
            weeks: 4,
            baseline_days: 7,
            break_weeks: 2,
            intention: "Less snappy with my kids".into(),
            own_items: vec!["Patience".into(), "  ".into()],
        }
    }

    #[test]
    fn a_program_is_saved_and_read_back() {
        let c = journal();
        let id = create(&c, &fadiman()).unwrap();
        let p = get(&c, id).unwrap().unwrap();
        assert_eq!((p.schedule.as_str(), p.weeks, p.baseline_days, p.break_weeks), ("fadiman", 4, 7, 2));
        assert_eq!(p.own_items, vec!["Patience".to_string()], "blank items are dropped");
        assert_eq!(p.weekdays, Vec::<u8>::new());
        assert_eq!(list(&c).unwrap().len(), 1);
    }

    #[test]
    fn a_bad_plan_says_what_is_wrong() {
        let bad = |f: fn(&mut NewProgram)| {
            let mut p = fadiman();
            f(&mut p);
            validate(&p).unwrap_err()
        };
        assert!(bad(|p| p.schedule = "daily".into()).contains("schedule"));
        assert!(bad(|p| { p.schedule = "weekdays".into(); p.weekdays = vec![]; }).contains("days of the week"));
        assert!(bad(|p| p.weeks = 0).contains("1 to 26"));
        assert!(bad(|p| p.baseline_days = 3).contains("a week"));
        assert!(bad(|p| p.start_date = "next monday".into()).contains("date"));
        assert!(bad(|p| p.own_items = vec!["a".into(); 6]).contains("Up to 5"));
        let mut ok = fadiman();
        ok.schedule = "weekdays".into();
        ok.weekdays = vec![4, 1, 4];
        let c = journal();
        let id = create(&c, &ok).unwrap();
        assert_eq!(get(&c, id).unwrap().unwrap().weekdays, vec![1, 4], "sorted, once each");
    }

    #[test]
    fn check_ins_take_known_items_and_the_who5() {
        let c = journal();
        let id = create(&c, &fadiman()).unwrap();
        let r = |xs: &[(&str, i64)]| xs.iter().map(|(k, v)| (k.to_string(), *v)).collect::<BTreeMap<_, _>>();
        log_checkin(&c, id, "2026-12-01", &r(&[("mood", 3), ("Patience", 2)]), Some(&[3, 3, 2, 4, 3]), "").unwrap();
        // The same day again replaces the ratings but keeps the WHO-5.
        log_checkin(&c, id, "2026-12-01", &r(&[("mood", 4)]), None, "better").unwrap();
        let got = checkins(&c, id).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].ratings, r(&[("mood", 4)]));
        assert_eq!(got[0].who5, Some(vec![3, 3, 2, 4, 3]));
        assert_eq!(got[0].note, "better");
        assert!(log_checkin(&c, id, "2026-12-02", &r(&[("joy", 3)]), None, "").unwrap_err().contains("isn't one"));
        assert!(log_checkin(&c, id, "2026-12-02", &r(&[("mood", 6)]), None, "").is_err());
        assert!(log_checkin(&c, id, "2026-12-02", &r(&[]), Some(&[1, 2, 3]), "").is_err());
        assert!(log_checkin(&c, id, "2026-12-02", &r(&[]), None, " ").unwrap_err().contains("Nothing"));
        assert!(log_checkin(&c, 999, "2026-12-02", &r(&[("mood", 3)]), None, "").is_err());
    }

    #[test]
    fn the_view_has_the_programs_substance_by_any_name_and_nothing_else() {
        let c = journal();
        let id = create(&c, &fadiman()).unwrap();
        c.execute("INSERT INTO experiences (id, title, started_at) VALUES (1, 'a', '2026-12-07T08:00:00Z')", []).unwrap();
        c.execute("INSERT INTO experiences (id, title, started_at, sitting) VALUES (2, 'theirs', '2026-12-08T08:00:00Z', 1)", []).unwrap();
        for (exp, name, at) in [
            (1, "Psilocybin Mushrooms", "2026-12-07T08:00:00Z"),
            (1, "psilocybin mushrooms", "2026-12-10T08:00:00Z"),
            (1, "LSD", "2026-12-10T08:00:00Z"),
            (1, "Psilocybin Mushrooms", "2027-03-01T08:00:00Z"),
            (2, "Psilocybin Mushrooms", "2026-12-08T08:00:00Z"),
        ] {
            c.execute(
                "INSERT INTO doses (experience_id, substance_name, amount, unit, taken_at) VALUES (?1, ?2, 0.15, 'g', ?3)",
                params![exp, name, at],
            )
            .unwrap();
        }
        let v = view(&c, id).unwrap().unwrap();
        let days: Vec<&str> = v.doses.iter().map(|d| &d.taken_at[..10]).collect();
        assert_eq!(days, ["2026-12-07", "2026-12-10"], "not LSD, not after the break, not a sitting for someone");
    }

    #[test]
    fn ending_reflecting_and_deleting() {
        let c = journal();
        let id = create(&c, &fadiman()).unwrap();
        end(&c, id, Some("2026-12-20")).unwrap();
        set_reflection(&c, id, " Calmer mornings, maybe. ").unwrap();
        let p = get(&c, id).unwrap().unwrap();
        assert_eq!((p.ended_on.as_deref(), p.reflection.as_str()), (Some("2026-12-20"), "Calmer mornings, maybe."));
        end(&c, id, None).unwrap();
        assert_eq!(get(&c, id).unwrap().unwrap().ended_on, None);
        log_checkin(&c, id, "2026-12-01", &BTreeMap::from([("mood".to_string(), 3)]), None, "").unwrap();
        delete(&c, id).unwrap();
        assert!(get(&c, id).unwrap().is_none());
        assert_eq!(c.query_row("SELECT count(*) FROM md_checkins", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        assert!(end(&c, id, None).is_err());
    }
}
