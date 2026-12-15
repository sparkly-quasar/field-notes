// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Tauri command surface exposed to the Svelte frontend. All journal data lives
//! in a single on-device SQLite connection guarded by a mutex.

use crate::contribute;
use crate::db::{self, *};
use crate::devices::{DeviceInfo, Devices};
use crate::keychain;
use crate::prefs::{Prefs, ServerPrefs};
use crate::tailnet::Tailnet;
use crate::interactions::{self, Warning};
use crate::knowledge::Hit;
use crate::ollama::{self, AiStatus, ChatMsg};
use crate::portal::{self, Portal};
use crate::pw::{self, PwInfo};
use crate::{Db, Knowledge};
use crate::stats::{self, parse_ts};
use crate::suggest;
use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;
use tauri::{AppHandle, Manager, State};

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[tauri::command]
pub fn interaction_classes() -> Vec<&'static str> {
    interactions::CLASSES.to_vec()
}

/// The named combinations the checker recognizes ("the Borax combo"): their
/// parts, the recipe's figures, provenance and synergy note. Static reference
/// data, so it needs no journal and is the same on every device.
#[tauri::command]
pub fn list_combos() -> &'static [field_notes_core::combos::Combo] {
    field_notes_core::combos::COMBOS
}

#[tauri::command]
pub fn list_substances(db: State<'_, Db>) -> Result<Vec<Substance>, String> {
    list_substances_in(&db)
}

/// [`list_substances`] against any person's journal (the portal picks it by device).
pub fn list_substances_in(db: &Db) -> Result<Vec<Substance>, String> {
    db.with(db::list_substances)
}

#[tauri::command]
pub fn add_substance(db: State<'_, Db>, input: SubstanceInput) -> Result<Substance, String> {
    add_substance_in(&db, input)
}

/// [`add_substance`] against any person's journal (the portal picks it by device).
pub fn add_substance_in(db: &Db, input: SubstanceInput) -> Result<Substance, String> {
    db.with(|c| db::add_substance(c, &input))
}

/// Answer the same question `log_dose` answers, with the same evidence: the class
/// rules *and* DoseWiki's graded interaction lists. If the journal is locked we
/// can't reach either the user's classifications or the cached reference data, so
/// we fall back to the built-in classes rather than going silent.
///
/// With `doses`, the question is about doses taken at known times instead (a
/// quick log against the entries around it): pairs that never overlapped drop
/// out and pairs that only met past a peak are softened, as within one session.
/// Same shape as the phone engine's `session_warnings`.
#[tauri::command]
pub fn check_combo(db: State<'_, Db>, names: Vec<String>, doses: Option<Vec<TimedDoseIn>>) -> Vec<Warning> {
    check_combo_in(&db, names, doses)
}

/// One dose for a timed [`check_combo`]: `at_min` is minutes since the epoch.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct TimedDoseIn {
    pub substance_name: String,
    #[serde(default)]
    pub route: String,
    pub at_min: Option<f64>,
    /// The amount and what the dose was, when known: they add dose-profile
    /// context (kratom by amount, diphenhydramine's deliriant range). Older
    /// callers leave them out, and get the same warnings as before.
    #[serde(default)]
    pub amount: Option<f64>,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub form: String,
    #[serde(default)]
    pub per_unit: Option<f64>,
    #[serde(default)]
    pub per_unit_unit: String,
}

/// [`check_combo`] against any person's journal (the portal picks it by device).
pub fn check_combo_in(db: &Db, names: Vec<String>, doses: Option<Vec<TimedDoseIn>>) -> Vec<Warning> {
    if let Some(doses) = doses.filter(|d| !d.is_empty()) {
        let timed: Vec<field_notes_core::check::TimedDose> = doses
            .iter()
            .map(|d| field_notes_core::check::TimedDose {
                name: d.substance_name.clone(),
                route: d.route.clone(),
                at_min: d.at_min,
            })
            .collect();
        let with_context = db.with(|c| {
            let mut w = db::timed_warnings(c, &timed);
            let profiled: Vec<db::ProfiledDose> = doses
                .iter()
                .map(|d| db::ProfiledDose {
                    name: d.substance_name.clone(),
                    at_min: d.at_min,
                    profile: db::profile_for(c, &d.substance_name, d.amount, &d.unit, &d.route, &d.form, d.per_unit, &d.per_unit_unit),
                })
                .collect();
            db::profile_context(c, &profiled, &mut w);
            Ok(w)
        });
        if let Ok(w) = with_context {
            return w;
        }
        // Locked: fall through to the untimed backstop over the same names.
        let names: Vec<String> = doses.into_iter().map(|d| d.substance_name).collect();
        return check_combo_in(db, names, None);
    }
    db.with(|c| Ok(db::combo_warnings(c, &names))).unwrap_or_else(|_| {
        let subs: Vec<(String, Vec<String>)> =
            names.iter().map(|n| (n.clone(), interactions::builtin_classes(n))).collect();
        interactions::check(&subs)
    })
}

#[tauri::command]
pub fn create_experience(db: State<'_, Db>, input: ExperienceInput) -> Result<Experience, String> {
    create_experience_in(&db, input)
}

/// [`create_experience`] against any person's journal (the portal picks it by device).
pub fn create_experience_in(db: &Db, input: ExperienceInput) -> Result<Experience, String> {
    db.with(|c| db::create_experience(c, &input))
}

#[tauri::command]
pub fn list_experiences(db: State<'_, Db>) -> Result<Vec<ExperienceSummary>, String> {
    list_experiences_in(&db)
}

/// [`list_experiences`] against any person's journal (the portal picks it by device).
pub fn list_experiences_in(db: &Db) -> Result<Vec<ExperienceSummary>, String> {
    db.with(db::list_experiences)
}

#[tauri::command]
pub fn get_experience(db: State<'_, Db>, id: i64) -> Result<ExperienceDetail, String> {
    get_experience_in(&db, id)
}

/// [`get_experience`] against any person's journal (the portal picks it by device).
pub fn get_experience_in(db: &Db, id: i64) -> Result<ExperienceDetail, String> {
    db.with(|c| db::get_experience(c, id))
}

#[tauri::command]
pub fn end_experience(
    db: State<'_, Db>,
    id: i64,
    ended_at: String,
    rating: Option<i64>,
    notes: String,
) -> Result<Experience, String> {
    end_experience_in(&db, id, ended_at, rating, notes)
}

/// [`end_experience`] against any person's journal (the portal picks it by device).
pub fn end_experience_in(db: &Db, id: i64, ended_at: String, rating: Option<i64>, notes: String) -> Result<Experience, String> {
    db.with(|c| db::end_experience(c, id, &ended_at, rating, &notes))
}

#[derive(Serialize)]
pub struct LogDoseResult {
    pub dose: Dose,
    pub warnings: Vec<Warning>,
}

#[tauri::command]
pub fn log_dose(db: State<'_, Db>, input: DoseInput) -> Result<LogDoseResult, String> {
    log_dose_in(&db, input)
}

/// [`log_dose`] against any person's journal (the portal picks it by device).
pub fn log_dose_in(db: &Db, input: DoseInput) -> Result<LogDoseResult, String> {
    let (dose, warnings) = db.with(|c| db::log_dose(c, &input))?;
    Ok(LogDoseResult { dose, warnings })
}

#[tauri::command]
pub fn add_timeline_event(db: State<'_, Db>, input: TimelineInput) -> Result<TimelineEvent, String> {
    add_timeline_event_in(&db, input)
}

/// [`add_timeline_event`] against any person's journal (the portal picks it by device).
pub fn add_timeline_event_in(db: &Db, input: TimelineInput) -> Result<TimelineEvent, String> {
    db.with(|c| db::add_timeline_event(c, &input))
}

/// Usage stats (roadmap #2) for doses at or after `since`, or all time. Read-only.
#[tauri::command]
pub fn usage_stats(db: State<'_, Db>, since: Option<String>) -> Result<stats::UsageStats, String> {
    usage_stats_in(&db, since)
}

/// [`usage_stats`] against any person's journal (the portal picks it by device).
pub fn usage_stats_in(db: &Db, since: Option<String>) -> Result<stats::UsageStats, String> {
    db.with(|c| stats::usage_stats(c, since.as_deref()))
}

#[tauri::command]
pub fn usage_by_substance(db: State<'_, Db>) -> Result<Vec<SubstanceUsage>, String> {
    usage_by_substance_in(&db)
}

/// [`usage_by_substance`] against any person's journal (the portal picks it by device).
pub fn usage_by_substance_in(db: &Db) -> Result<Vec<SubstanceUsage>, String> {
    db.with(db::usage_by_substance)
}

// ---------- edit & delete ----------

#[tauri::command]
pub fn update_experience(db: State<'_, Db>, id: i64, update: ExperienceUpdate) -> Result<Experience, String> {
    update_experience_in(&db, id, update)
}

/// [`update_experience`] against any person's journal (the portal picks it by device).
pub fn update_experience_in(db: &Db, id: i64, update: ExperienceUpdate) -> Result<Experience, String> {
    db.with(|c| db::update_experience(c, id, &update))
}

/// "Doesn't need a write-up." Exposed to the phone and routed for a client.
#[tauri::command]
pub fn set_writeup_skipped(db: State<'_, Db>, id: i64, skipped: bool) -> Result<Experience, String> {
    set_writeup_skipped_in(&db, id, skipped)
}

/// [`set_writeup_skipped`] against any person's journal (the portal picks it by device).
pub fn set_writeup_skipped_in(db: &Db, id: i64, skipped: bool) -> Result<Experience, String> {
    db.with(|c| db::set_writeup_skipped(c, id, skipped))
}

#[tauri::command]
pub fn update_dose(db: State<'_, Db>, id: i64, update: DoseUpdate) -> Result<Dose, String> {
    update_dose_in(&db, id, update)
}

/// [`update_dose`] against any person's journal (the portal picks it by device).
pub fn update_dose_in(db: &Db, id: i64, update: DoseUpdate) -> Result<Dose, String> {
    db.with(|c| db::update_dose(c, id, &update))
}

// ---------- bedtime ----------

/// When the person usually goes to bed, for the time-of-day card: a local
/// 24-hour time ("23:00"), "varies", "skip" (asked and not answered), or `None`
/// to forget it (the card asks again). Kept in the journal so the phone and the
/// computer agree.
#[tauri::command]
pub fn set_bedtime(db: State<'_, Db>, value: Option<String>) -> Result<(), String> {
    set_bedtime_in(&db, value)
}

/// [`set_bedtime`] against any person's journal (the portal picks it by device).
pub fn set_bedtime_in(db: &Db, value: Option<String>) -> Result<(), String> {
    let value = value.map(|v| v.trim().to_lowercase());
    if let Some(v) = &value {
        if !is_bedtime(v) {
            return Err("A bedtime is a time like 23:00, or \"varies\".".into());
        }
    }
    db.with(|c| db::set_setting(c, "bedtime", value.as_deref()))
}

fn is_bedtime(v: &str) -> bool {
    if v == "varies" || v == "skip" {
        return true;
    }
    match v.split_once(':') {
        Some((h, m)) => {
            h.len() <= 2 && m.len() == 2 && h.parse::<u8>().is_ok_and(|h| h < 24) && m.parse::<u8>().is_ok_and(|m| m < 60)
        }
        None => false,
    }
}

// ---------- sleep (step 6) ----------

#[derive(Debug, Clone, serde::Serialize)]
pub struct SleepCheckin {
    /// The person asked to be asked.
    pub enabled: bool,
    /// Their rating for that night, if they've given one.
    pub rating: Option<i64>,
}

/// Whether to ask "How did you sleep?" about `night` (the local date of the
/// evening): only when the person turned it on, and haven't answered.
#[tauri::command]
pub fn sleep_checkin(db: State<'_, Db>, night: String) -> Result<SleepCheckin, String> {
    sleep_checkin_in(&db, night)
}

/// [`sleep_checkin`] against any person's journal (the portal picks it by device).
pub fn sleep_checkin_in(db: &Db, night: String) -> Result<SleepCheckin, String> {
    db.with(|c| Ok(SleepCheckin { enabled: db::sleep_checkin_on(c)?, rating: db::sleep_rating(c, &night)? }))
}

/// Rate a night 1 to 5, or take it back with `None`.
#[tauri::command]
pub fn log_sleep(db: State<'_, Db>, night: String, rating: Option<i64>) -> Result<(), String> {
    log_sleep_in(&db, night, rating)
}

/// [`log_sleep`] against any person's journal (the portal picks it by device).
pub fn log_sleep_in(db: &Db, night: String, rating: Option<i64>) -> Result<(), String> {
    if chrono::NaiveDate::parse_from_str(&night, "%Y-%m-%d").is_err() {
        return Err("A night is a date like 2026-10-05.".into());
    }
    if rating.is_some_and(|r| !(1..=5).contains(&r)) {
        return Err("A night is rated 1 to 5.".into());
    }
    db.with(|c| db::log_sleep(c, &night, rating))
}

/// Ask how the person slept each morning, or stop asking. Ratings already given
/// stay.
#[tauri::command]
pub fn set_sleep_checkin(db: State<'_, Db>, on: bool) -> Result<(), String> {
    set_sleep_checkin_in(&db, on)
}

/// [`set_sleep_checkin`] against any person's journal (the portal picks it by device).
pub fn set_sleep_checkin_in(db: &Db, on: bool) -> Result<(), String> {
    db.with(|c| db::set_setting(c, "sleep_checkin", on.then_some("on")))
}

// ---------- routine and as-needed (kinds.rs) ----------

/// The question to ask about a substance just logged, if any: "is this part of
/// your routine?" or "how do you take this?". Asked rarely, and never nagged.
#[tauri::command]
pub fn kind_question(db: State<'_, Db>, substance: String) -> Result<Option<crate::kinds::KindQuestion>, String> {
    kind_question_in(&db, substance)
}

/// [`kind_question`] against any person's journal (the portal picks it by device).
pub fn kind_question_in(db: &Db, substance: String) -> Result<Option<crate::kinds::KindQuestion>, String> {
    db.with(|c| crate::kinds::question(c, &substance, chrono::Utc::now()))
}

/// A dependence or withdrawal note for a substance just logged, the first time
/// its pattern shows up (patterns.rs). Each appears once this way.
#[tauri::command]
pub fn pattern_note(db: State<'_, Db>, substance: String) -> Result<Option<crate::patterns::PatternNote>, String> {
    pattern_note_in(&db, substance)
}

/// [`pattern_note`] against any person's journal (the portal picks it by device).
pub fn pattern_note_in(db: &Db, substance: String) -> Result<Option<crate::patterns::PatternNote>, String> {
    db.with(|c| crate::patterns::take_new(c, &substance, chrono::Utc::now()))
}

#[tauri::command]
pub fn answer_kind_question(db: State<'_, Db>, substance: String, ask: String, answer: String) -> Result<(), String> {
    answer_kind_question_in(&db, substance, ask, answer)
}

/// [`answer_kind_question`] against any person's journal (the portal picks it by device).
pub fn answer_kind_question_in(db: &Db, substance: String, ask: String, answer: String) -> Result<(), String> {
    db.with(|c| Ok(crate::kinds::answer(c, &substance, &ask, &answer, chrono::Utc::now())))?
}

/// What to ask about a substance just logged that Field Notes knows little about:
/// its drug class, how long it lasts, or both (unknowns.rs). Asked once each.
#[tauri::command]
pub fn substance_question(db: State<'_, Db>, substance: String) -> Result<Option<crate::unknowns::UnknownQuestion>, String> {
    substance_question_in(&db, substance)
}

/// [`substance_question`] against any person's journal (the portal picks it by device).
pub fn substance_question_in(db: &Db, substance: String) -> Result<Option<crate::unknowns::UnknownQuestion>, String> {
    db.with(|c| crate::unknowns::question(c, &substance))
}

/// That question was answered or skipped: don't ask it again.
#[tauri::command]
pub fn substance_question_done(db: State<'_, Db>, substance: String) -> Result<(), String> {
    substance_question_done_in(&db, substance)
}

/// [`substance_question_done`] against any person's journal (the portal picks it by device).
pub fn substance_question_done_in(db: &Db, substance: String) -> Result<(), String> {
    db.with(|c| crate::unknowns::done(c, &substance))
}

/// Save what kind of drug a substance is, as its catalogue classes. Only the
/// classes change on an existing entry.
#[tauri::command]
pub fn set_substance_classes(db: State<'_, Db>, substance: String, classes: Vec<String>) -> Result<(), String> {
    set_substance_classes_in(&db, substance, classes)
}

/// [`set_substance_classes`] against any person's journal (the portal picks it by device).
pub fn set_substance_classes_in(db: &Db, substance: String, classes: Vec<String>) -> Result<(), String> {
    db.with(|c| crate::unknowns::set_classes(c, &substance, &classes))
}

/// Mark how a substance is taken, by hand: "" (as experiences), "routine" or
/// "as_needed". Any substance, any kind; it changes where doses show in Stats,
/// never whether they count.
#[tauri::command]
pub fn set_substance_kind(db: State<'_, Db>, substance: String, kind: String) -> Result<(), String> {
    set_substance_kind_in(&db, substance, kind)
}

/// [`set_substance_kind`] against any person's journal (the portal picks it by device).
pub fn set_substance_kind_in(db: &Db, substance: String, kind: String) -> Result<(), String> {
    if !["", crate::kinds::ROUTINE, crate::kinds::AS_NEEDED].contains(&kind.as_str()) {
        return Err(format!("Not a way of taking something: {kind}"));
    }
    db.with(|c| crate::kinds::set_kind(c, &substance, &kind))
}

// ---------- strains ----------

/// Strains already logged for a substance, newest first: offered when logging
/// another mushroom or truffle dose.
#[tauri::command]
pub fn list_strains(db: State<'_, Db>, substance: String) -> Result<Vec<String>, String> {
    list_strains_in(&db, substance)
}

/// [`list_strains`] against any person's journal (the portal picks it by device).
pub fn list_strains_in(db: &Db, substance: String) -> Result<Vec<String>, String> {
    db.with(|c| db::list_strains(c, &substance))
}

// ---------- capsule kinds ----------

/// Saved capsule (pill, tab) kinds for a substance: "00 caps, 0.45 g".
#[tauri::command]
pub fn list_unit_kinds(db: State<'_, Db>, substance: String) -> Result<Vec<db::UnitKind>, String> {
    list_unit_kinds_in(&db, substance)
}

/// [`list_unit_kinds`] against any person's journal (the portal picks it by device).
pub fn list_unit_kinds_in(db: &Db, substance: String) -> Result<Vec<db::UnitKind>, String> {
    db.with(|c| db::list_unit_kinds(c, &substance))
}

#[tauri::command]
pub fn save_unit_kind(db: State<'_, Db>, substance: String, kind: db::UnitKind) -> Result<db::UnitKind, String> {
    save_unit_kind_in(&db, substance, kind)
}

/// [`save_unit_kind`] against any person's journal (the portal picks it by device).
/// The amount must be a weight: that's what makes a capsule count comparable.
pub fn save_unit_kind_in(db: &Db, substance: String, kind: db::UnitKind) -> Result<db::UnitKind, String> {
    if kind.label.trim().is_empty() || substance.trim().is_empty() {
        return Err("Name the capsule and the substance it's for.".into());
    }
    if !(kind.per_unit.is_finite() && kind.per_unit > 0.0) || !stats::is_mass_unit(&kind.per_unit_unit) {
        return Err("How much is in each one? Give an amount in µg, mg or g.".into());
    }
    db.with(|c| db::save_unit_kind(c, &substance, &kind))
}

#[tauri::command]
pub fn delete_unit_kind(db: State<'_, Db>, id: i64) -> Result<(), String> {
    delete_unit_kind_in(&db, id)
}

/// [`delete_unit_kind`] against any person's journal (the portal picks it by device).
/// Past doses keep their own copy of the amount.
pub fn delete_unit_kind_in(db: &Db, id: i64) -> Result<(), String> {
    db.with(|c| db::delete_unit_kind(c, id))
}

// ---------- plans ----------

/// Every plan, the soonest first (`plans.rs`). Plans are their own section:
/// nothing here is an experience or a dose.
#[tauri::command]
pub fn list_plans(db: State<'_, Db>) -> Result<Vec<crate::plans::Plan>, String> {
    list_plans_in(&db)
}

/// [`list_plans`] against any person's journal (the portal picks it by device).
pub fn list_plans_in(db: &Db) -> Result<Vec<crate::plans::Plan>, String> {
    db.with(crate::plans::list)
}

/// Add a plan, or replace one (with its `id`).
#[tauri::command]
pub fn save_plan(db: State<'_, Db>, plan: crate::plans::PlanIn) -> Result<crate::plans::Plan, String> {
    save_plan_in(&db, plan)
}

/// [`save_plan`] against any person's journal (the portal picks it by device).
pub fn save_plan_in(db: &Db, plan: crate::plans::PlanIn) -> Result<crate::plans::Plan, String> {
    let plan = crate::plans::clean(plan)?;
    db.with(|c| crate::plans::save(c, &plan))?
        .ok_or_else(|| "That plan has been discarded, so it can't be saved. Start a new one.".into())
}

/// Say what became of a plan: the trip report it was for, that it didn't
/// happen, or neither. The person's pick, never matched by time (`plans::link`).
#[tauri::command]
pub fn link_plan(db: State<'_, Db>, id: i64, outcome: crate::plans::Outcome) -> Result<crate::plans::Plan, String> {
    link_plan_in(&db, id, outcome)
}

/// [`link_plan`] against any person's journal (the portal picks it by device).
pub fn link_plan_in(db: &Db, id: i64, outcome: crate::plans::Outcome) -> Result<crate::plans::Plan, String> {
    db.with(|c| Ok(crate::plans::link(c, id, outcome)))??
        .ok_or_else(|| "That plan has been discarded.".into())
}

/// Discard a plan, leaving nothing of it in the journal file (`plans::delete`).
#[tauri::command]
pub fn delete_plan(db: State<'_, Db>, tagging: State<'_, Tagging>, id: i64) -> Result<(), String> {
    delete_plan_in(&db, id)?;
    // Anyone tagged who hasn't answered yet: the plan is gone, so is the tag.
    tagging.withdraw_plan(OWNER, id);
    Ok(())
}

/// [`delete_plan`] against any person's journal (the portal picks it by device).
pub fn delete_plan_in(db: &Db, id: i64) -> Result<(), String> {
    db.with(|c| crate::plans::delete(c, id))
}

#[tauri::command]
pub fn update_timeline_event(db: State<'_, Db>, id: i64, update: TimelineUpdate) -> Result<TimelineEvent, String> {
    update_timeline_event_in(&db, id, update)
}

/// [`update_timeline_event`] against any person's journal (the portal picks it by device).
pub fn update_timeline_event_in(db: &Db, id: i64, update: TimelineUpdate) -> Result<TimelineEvent, String> {
    db.with(|c| db::update_timeline_event(c, id, &update))
}

#[tauri::command]
pub fn delete_experience(db: State<'_, Db>, id: i64) -> Result<(), String> {
    delete_experience_in(&db, id)
}

/// [`delete_experience`] against any person's journal (the portal picks it by device).
pub fn delete_experience_in(db: &Db, id: i64) -> Result<(), String> {
    db.with(|c| db::delete_experience(c, id))
}

/// Remove exact duplicate entries, keeping the oldest of each. Returns how many.
#[tauri::command]
pub fn remove_duplicate_entries(db: State<'_, Db>) -> Result<usize, String> {
    remove_duplicate_entries_in(&db)
}

/// [`remove_duplicate_entries`] against any person's journal (the portal picks it by device).
pub fn remove_duplicate_entries_in(db: &Db) -> Result<usize, String> {
    db.with(db::remove_duplicate_experiences)
}

#[tauri::command]
pub fn delete_dose(db: State<'_, Db>, id: i64) -> Result<(), String> {
    delete_dose_in(&db, id)
}

/// [`delete_dose`] against any person's journal (the portal picks it by device).
pub fn delete_dose_in(db: &Db, id: i64) -> Result<(), String> {
    db.with(|c| db::delete_dose(c, id))
}

#[tauri::command]
pub fn delete_timeline_event(db: State<'_, Db>, id: i64) -> Result<(), String> {
    delete_timeline_event_in(&db, id)
}

/// [`delete_timeline_event`] against any person's journal (the portal picks it by device).
pub fn delete_timeline_event_in(db: &Db, id: i64) -> Result<(), String> {
    db.with(|c| db::delete_timeline_event(c, id))
}

#[tauri::command]
pub fn delete_substance(db: State<'_, Db>, id: i64) -> Result<(), String> {
    delete_substance_in(&db, id)
}

/// [`delete_substance`] against any person's journal (the portal picks it by device).
pub fn delete_substance_in(db: &Db, id: i64) -> Result<(), String> {
    db.with(|c| db::delete_substance(c, id))
}

// ---------- DoseWiki reference cache ----------

#[derive(Serialize)]
pub struct PwStatus {
    pub count: i64,
    /// Date of the bundled DoseWiki snapshot (not a per-device fetch time).
    pub snapshot: &'static str,
}

/// (Re)load the reference cache from the bundled DoseWiki snapshot. This reads a
/// local resource file only — no network call is ever made.
#[tauri::command]
pub fn pw_update(app: AppHandle, db: State<'_, Db>) -> Result<usize, String> {
    let subs = pw::load_bundled(&app)?;
    db.with_mut(|c| db::pw_replace_all(c, &subs))
}

#[tauri::command]
pub fn pw_status(db: State<'_, Db>) -> Result<PwStatus, String> {
    pw_status_in(&db)
}

/// [`pw_status`] against any person's journal (the portal picks it by device).
pub fn pw_status_in(db: &Db) -> Result<PwStatus, String> {
    let (count, _last_fetched) = db.with(db::pw_status)?;
    Ok(PwStatus { count, snapshot: pw::DOSEWIKI_SNAPSHOT })
}

/// Reload the bundled dose reference into the (open) cache. Shared by startup and
/// the unlock flow. Silent on failure — the reference is non-critical.
pub(crate) fn refresh_dose_reference<R: tauri::Runtime>(app: &AppHandle<R>, db: &Db) {
    match pw::load_bundled(app) {
        Ok(subs) => {
            if let Err(e) = db.with_mut(|c| db::pw_replace_all(c, &subs)) {
                eprintln!("failed to populate dose reference cache: {e}");
            }
        }
        Err(e) => eprintln!("failed to load bundled dose reference: {e}"),
    }
}

/// Names and street names from the dose reference, for matching pasted logs.
/// The substance a typed name clearly means ("acid" → LSD), if any, so a dose
/// is saved under it. `None`: keep it as written.
#[tauri::command]
pub fn canonical_name(db: State<'_, Db>, name: String) -> Result<Option<String>, String> {
    canonical_name_in(&db, name)
}

/// [`canonical_name`] against any person's journal (the portal picks it by device).
pub fn canonical_name_in(db: &Db, name: String) -> Result<Option<String>, String> {
    db.with(|c| Ok(db::name_index(c)?.canonical(&name)))
}

#[tauri::command]
pub fn pw_names(db: State<'_, Db>) -> Result<Vec<db::PwName>, String> {
    pw_names_in(&db)
}

/// [`pw_names`] against any person's journal (the portal picks it by device).
pub fn pw_names_in(db: &Db) -> Result<Vec<db::PwName>, String> {
    db.with(db::pw_names)
}

#[tauri::command]
pub fn pw_lookup(db: State<'_, Db>, name: String) -> Result<Option<PwInfo>, String> {
    pw_lookup_in(&db, name)
}

/// [`pw_lookup`] against any person's journal (the portal picks it by device).
pub fn pw_lookup_in(db: &Db, name: String) -> Result<Option<PwInfo>, String> {
    db.with(|c| db::pw_lookup(c, &name))
}

/// How long a substance lasts, as the person entered it.
#[tauri::command]
pub fn my_ref_get(db: State<'_, Db>, name: String) -> Result<Option<db::MyTimings>, String> {
    my_ref_get_in(&db, name)
}

pub fn my_ref_get_in(db: &Db, name: String) -> Result<Option<db::MyTimings>, String> {
    db.with(|c| db::my_ref(c, &name))
}

/// Save how long a substance lasts, for one the dose reference has no timings
/// for. It fills only the timings the reference leaves empty.
#[tauri::command]
pub fn my_ref_set(db: State<'_, Db>, name: String, timings: db::MyTimings) -> Result<(), String> {
    my_ref_set_in(&db, name, timings)
}

pub fn my_ref_set_in(db: &Db, name: String, mut timings: db::MyTimings) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("Say which substance these timings are for.".into());
    }
    timings.route = timings.route.trim().to_lowercase();
    if timings.route.is_empty() {
        return Err("Say how it's taken (oral, for example).".into());
    }
    for t in [&mut timings.onset, &mut timings.come_up, &mut timings.peak, &mut timings.offset, &mut timings.after_effects, &mut timings.total] {
        *t = t.take().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    }
    db.with(|c| db::set_my_ref(c, &name, &timings))
}

#[tauri::command]
pub fn my_ref_delete(db: State<'_, Db>, name: String) -> Result<(), String> {
    my_ref_delete_in(&db, name)
}

pub fn my_ref_delete_in(db: &Db, name: String) -> Result<(), String> {
    db.with(|c| db::delete_my_ref(c, &name))
}

// ---------- local AI setup (Ollama) ----------

#[tauri::command]
pub fn ai_status() -> AiStatus {
    ollama::status()
}

#[tauri::command]
pub fn ai_recommended_models() -> Vec<(String, String)> {
    ollama::RECOMMENDED_MODELS.iter().map(|(t, l)| (t.to_string(), l.to_string())).collect()
}

#[tauri::command]
pub async fn ai_install(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || ollama::install(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn ai_start() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(ollama::ensure_serving)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn ai_pull(app: AppHandle, tag: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || ollama::pull(&app, &tag))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn ai_remove(app: AppHandle, tag: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || ollama::remove(&app, &tag))
        .await
        .map_err(|e| e.to_string())?
}

/// One-button move to the recommended model: download it, then drop the old one.
#[tauri::command]
pub async fn ai_switch_model(app: AppHandle, from: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || ollama::switch_model(&app, &from))
        .await
        .map_err(|e| e.to_string())??;
    Ok(ollama::PREFERRED_MODEL.to_string())
}

/// Which model the app recommends, so the UI can spot an outdated choice without
/// hardcoding a tag of its own.
#[tauri::command]
pub fn ai_preferred_model() -> &'static str {
    ollama::PREFERRED_MODEL
}

// ---------- companion (local LLM) ----------

#[tauri::command]
pub fn ollama_up() -> bool {
    ollama::api_up()
}

#[tauri::command]
pub fn ollama_models() -> Vec<String> {
    ollama::list_models()
}

/// Build a read-only context string describing the doses + interaction flags of
/// an experience, so the companion is aware of the current session.
fn session_context(conn: &rusqlite::Connection, id: i64) -> Option<String> {
    let detail = db::get_experience(conn, id).ok()?;
    if detail.doses.is_empty() {
        return None;
    }
    let title = if detail.experience.title.is_empty() {
        "untitled".to_string()
    } else {
        detail.experience.title.clone()
    };
    // A session the person attached for integration is over, not happening now.
    // Without this distinction the model reads a weeks-old experience as live and
    // offers stay-hydrated advice for doses long since worn off. An ended session
    // (has an `ended_at`) is framed as past; an open one stays current.
    let (header, doses_label) = if detail.experience.ended_at.is_some() {
        (
            "A PAST EXPERIENCE the person wants to talk through — for reflection or integration, \
             not happening now. Do not treat these doses as still active.",
            "Doses that were logged",
        )
    } else {
        ("CURRENT EXPERIENCE CONTEXT (from the user's private journal).", "Doses logged so far")
    };
    let mut s = format!("{header}\nExperience: \"{title}\".\n");
    // Kept as a sitter: the doses are someone else's. Without this the model
    // reads them as the person's own and asks how *they* are feeling on them.
    if detail.experience.sitting {
        s.push_str(
            "The person is SITTING for someone else in this trip report. The doses below were \
             taken by the person being sat for, not by the person you're talking with.\n",
        );
    }
    s.push_str(&format!("{doses_label}:\n"));
    for d in &detail.doses {
        let amt = d.amount.map(|a| a.to_string()).unwrap_or_else(|| "?".into());
        let route = if d.route.is_empty() { String::new() } else { format!(" {}", d.route) };
        let form = if d.detail.form.is_empty() { String::new() } else { format!(" ({})", d.detail.form) };
        // What the amount tends to do (dose profiles), so support fits the dose:
        // a stimulating amount of kratom isn't a sedating one.
        let profile = d.profile.as_ref().map(|p| format!(": {}", p.note)).unwrap_or_default();
        s.push_str(&format!("- {} {}{}{}{}{}\n", d.substance_name, amt, d.unit, form, route, profile));
    }

    let names: Vec<String> = detail
        .doses
        .iter()
        .map(|d| d.substance_name.clone())
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect();
    let subs: Vec<(String, Vec<String>)> =
        names.iter().map(|n| (n.clone(), interactions::builtin_classes(n))).collect();
    let mut warns = interactions::check(&subs);
    warns.extend(db::pw_interaction_warnings(conn, &names));
    let warns = interactions::dedup_pairs(warns);
    if !warns.is_empty() {
        s.push_str("Known interaction flags for this combination:\n");
        for w in &warns {
            s.push_str(&format!("- [{}] {} + {}: {}\n", w.severity, w.a, w.b, w.message));
        }
    }
    Some(s)
}

/// Parse a pasted free-text experience into a structured preview (nothing saved).
/// Extract a structured record from pasted free text via the local model. Async +
/// off the UI thread: a parse is one blocking model call that runs for many seconds
/// (and used to freeze the whole window as a sync command, exactly like the
/// Companion did).
#[tauri::command]
pub async fn parse_experience(model: String, text: String) -> Result<ollama::ParsedExperience, String> {
    tauri::async_runtime::spawn_blocking(move || ollama::parse_experience(&model, &text))
        .await
        .map_err(|e| e.to_string())?
}

/// Commit a (reviewed) parsed experience to the journal: experience + doses +
/// timeline. Missing timestamps fall back to the experience start.
/// The one rule for an imported experience's times, applied before anything is
/// written:
///
/// - A dose or timeline time that doesn't parse is dropped, so it falls back to
///   the session start instead of reaching the journal as text like "T+2:00".
/// - `start` is the start the user confirmed in the review step; it wins over
///   whatever the model extracted.
/// - When the model found **no real date** (`started_at` missing or unparseable),
///   it still tends to stamp doses with a made-up date that carries the right
///   spacing (from "T+2:00" and the like). Those are shifted so the earliest lands
///   on the start, spacing kept. A report that was genuinely dated is left alone.
pub(crate) fn normalize_import(
    mut parsed: ollama::ParsedExperience,
    start: Option<String>,
) -> ollama::ParsedExperience {
    let dated = parsed.started_at.as_deref().and_then(parse_ts).is_some();
    let start = start
        .filter(|s| parse_ts(s).is_some())
        .or_else(|| parsed.started_at.clone().filter(|_| dated));

    let mut stamps: Vec<&mut Option<String>> = parsed
        .doses
        .iter_mut()
        .map(|d| &mut d.taken_at)
        .chain(parsed.timeline.iter_mut().map(|t| &mut t.at))
        .collect();
    for s in stamps.iter_mut() {
        if s.as_deref().and_then(parse_ts).is_none() {
            **s = None;
        }
    }

    if !dated {
        if let Some(base) = start.as_deref().and_then(parse_ts) {
            let times: Vec<DateTime<Utc>> =
                stamps.iter().filter_map(|s| s.as_deref().and_then(parse_ts)).collect();
            if let Some(earliest) = times.iter().min() {
                let shift = base - *earliest;
                for s in stamps.iter_mut() {
                    if let Some(t) = s.as_deref().and_then(parse_ts) {
                        **s = Some((t + shift).to_rfc3339_opts(SecondsFormat::Secs, true));
                    }
                }
            }
        }
    }

    parsed.started_at = start;
    parsed
}

#[tauri::command]
pub fn import_experience(
    db: State<'_, Db>,
    parsed: ollama::ParsedExperience,
    start: Option<String>,
) -> Result<Experience, String> {
    let parsed = normalize_import(parsed, start);
    let guard = db.conn.lock().unwrap();
    let conn = guard.as_ref().ok_or_else(Db::locked_err)?;
    let started = match parsed.started_at.as_deref() {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ','now')", [], |r| r.get::<_, String>(0)).map_err(err)?,
    };

    let exp = db::create_experience(
        conn,
        &ExperienceInput {
            kind: "session".into(),
            title: if parsed.title.is_empty() { "Imported experience".into() } else { parsed.title.clone() },
            intention: parsed.intention.clone(),
            setting: parsed.setting.clone(),
            started_at: started.clone(),
            sitting: false,
        },
    ).map_err(err)?;

    if !parsed.notes.is_empty() {
        db::update_experience(conn, exp.id, &ExperienceUpdate {
            title: exp.title.clone(),
            intention: exp.intention.clone(),
            setting: exp.setting.clone(),
            notes: parsed.notes.clone(),
            rating: None,
            started_at: started.clone(),
            ended_at: None,
            sitting: None,
        }).map_err(err)?;
    }

    for d in &parsed.doses {
        if d.substance.trim().is_empty() {
            continue;
        }
        let taken = d.taken_at.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| started.clone());
        let unit = if d.unit.is_empty() { "mg".to_string() } else { d.unit.clone() };
        db::log_dose(conn, &DoseInput {
            experience_id: exp.id,
            substance_name: d.substance.clone(),
            amount: d.amount,
            unit,
            route: d.route.clone(),
            taken_at: taken,
            note: d.note.clone(),
            detail: Default::default(),
        }).map_err(err)?;
    }

    for t in &parsed.timeline {
        if t.note.trim().is_empty() {
            continue;
        }
        let at = t.at.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| started.clone());
        db::add_timeline_event(conn, &TimelineInput {
            experience_id: exp.id,
            at,
            note: t.note.clone(),
            mood: t.mood.clone(),
            intensity: t.intensity,
        }).map_err(err)?;
    }

    Ok(exp)
}

#[derive(Serialize)]
pub struct CompanionReply {
    pub reply: String,
    /// Human-readable descriptions of any journal actions the model took.
    pub actions: Vec<String>,
    /// True if the model changed the journal (so the UI should refresh).
    pub journal_changed: bool,
    /// Measured generation speed of the turn's text, in tokens/sec, from Ollama's
    /// own stats. `None` when nothing was generated to measure (e.g. a turn that
    /// was only tool calls). The compute watcher uses it to catch a machine that
    /// has the RAM but is still painfully slow.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens_per_sec: Option<f64>,
}

fn sys(content: impl Into<String>) -> serde_json::Value {
    serde_json::json!({ "role": "system", "content": content.into() })
}

/// Tool definitions offered to the Companion.
///
/// Split by what they *do*, not by convenience. The **reference** tools
/// (`lookup_dose`, `check_interactions`, `search_knowledge`) are read-only and are
/// offered **always** — someone preparing ("is it safe to mix X and Y?") needs the
/// deterministic checker just as much as someone mid-session does, and without
/// these the model would answer that question from memory, which is precisely the
/// failure the deterministic layers exist to prevent. The **journal** tools mutate
/// a session and so require one to exist.
fn companion_tools(has_session: bool) -> serde_json::Value {
    let mut tools = reference_tools();
    if has_session {
        if let (Some(t), Some(j)) = (tools.as_array_mut(), journal_tools().as_array()) {
            t.extend(j.iter().cloned());
        }
    }
    tools
}

/// Read-only lookups. Safe with or without a session; always offered.
fn reference_tools() -> serde_json::Value {
    serde_json::json!([
        { "type": "function", "function": {
            "name": "lookup_dose",
            "description": "Look up the bundled dose reference (ranges, duration) for a substance. Facts only — never a prescription.",
            "parameters": { "type": "object", "properties": {
                "substance": { "type": "string" }
            }, "required": ["substance"] }
        }},
        { "type": "function", "function": {
            "name": "check_interactions",
            "description": "Check known interaction risks between two or more substances using the deterministic safety checker. This is authoritative; always prefer it over your own knowledge of combinations.",
            "parameters": { "type": "object", "properties": {
                "substances": { "type": "array", "items": { "type": "string" } }
            }, "required": ["substances"] }
        }},
        { "type": "function", "function": {
            "name": "search_knowledge",
            "description": "Search the offline DoseWiki reference for background prose about a substance: how it works (pharmacology), harm potential, tolerance, legality, history. Use this instead of answering from memory whenever the person asks what something does or how risky it is. NOT for doses or interaction verdicts — use lookup_dose and check_interactions for those, they are authoritative and this is not. Passages may be marked sparse or unreviewed; if they are, say so.",
            "parameters": { "type": "object", "properties": {
                "query": { "type": "string", "description": "what to look up, e.g. 'ketamine bladder harm' or 'MDMA neurotoxicity'" }
            }, "required": ["query"] }
        }}
    ])
}

/// Tools that write to the journal. Require an active session.
fn journal_tools() -> serde_json::Value {
    serde_json::json!([
        { "type": "function", "function": {
            "name": "log_dose",
            "description": "Record a dose the person reports having just taken, in the live trip report. Only call this when they clearly state they took something. Never suggest or initiate dosing.",
            "parameters": { "type": "object", "properties": {
                "substance": { "type": "string" },
                "amount": { "type": "number", "description": "amount taken; omit if unknown" },
                "unit": { "type": "string", "description": "e.g. mg, g, ug, ml" },
                "route": { "type": "string", "description": "e.g. oral, insufflated, sublingual" },
                "form": { "type": "string", "description": "only if they said it: for mushrooms dried, fresh, powdered or edible; for kratom leaf, extract or 7-oh" },
                "note": { "type": "string" }
            }, "required": ["substance"] }
        }},
        { "type": "function", "function": {
            "name": "add_note",
            "description": "Add a note/feeling to the live trip report's timeline at the current time.",
            "parameters": { "type": "object", "properties": {
                "note": { "type": "string" },
                "mood": { "type": "string" },
                "intensity": { "type": "integer", "description": "1-10 subjective intensity, if given" }
            }, "required": ["note"] }
        }},
        { "type": "function", "function": {
            "name": "session_status",
            "description": "Get a summary of the live trip report: doses logged so far and any known interaction flags. Use for 'how am I doing?'.",
            "parameters": { "type": "object", "properties": {} }
        }}
    ])
}

fn arg_obj(call: &serde_json::Value) -> serde_json::Value {
    match call.pointer("/function/arguments") {
        Some(serde_json::Value::String(s)) => {
            serde_json::from_str(s).unwrap_or_else(|_| serde_json::json!({}))
        }
        Some(v) => v.clone(),
        None => serde_json::json!({}),
    }
}

fn now_iso(conn: &rusqlite::Connection) -> rusqlite::Result<String> {
    conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ','now')", [], |r| r.get(0))
}

/// The forms the Companion may record: `FORMS` in `src/lib/dosedetail.ts`.
const COMPANION_FORMS: &[&str] = &["dried", "fresh", "powdered", "edible", "leaf", "extract", "7-oh"];

/// Execute one Companion tool call against the journal. Returns (result text for
/// the model, optional human-readable action description, whether the journal changed).
fn run_companion_tool(
    db: &Db,
    kb: &Knowledge,
    experience_id: Option<i64>,
    name: &str,
    args: &serde_json::Value,
) -> Result<(String, Option<String>, bool), String> {
    let s = |k: &str| args.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    match name {
        "log_dose" => {
            let Some(id) = experience_id else {
                return Ok(("No live trip report to log into.".into(), None, false));
            };
            // In a report kept as a sitter, "I took" is the sitter's own dose and
            // "she took" is someone else's: neither is the model's to sort out.
            // Nothing is logged; the person does it themselves with + Dose.
            if db.with(|c| db::get_experience(c, id)).map(|d| d.experience.sitting).unwrap_or(false) {
                return Ok((
                    "Not logged: the person is sitting for someone in this trip report. Tell them to log it \
                     themselves with + Dose (into the report for the person they're sitting for, or as their \
                     own dose), so the two aren't mixed up."
                        .into(),
                    None,
                    false,
                ));
            }
            let substance = s("substance");
            if substance.trim().is_empty() {
                return Ok(("Missing substance name; nothing logged.".into(), None, false));
            }
            let amount = args.get("amount").and_then(|v| v.as_f64());
            let unit = { let u = s("unit"); if u.is_empty() { "mg".into() } else { u } };
            let route = s("route");
            let note = s("note");
            // Only a form the dose forms offer (`FORMS` in dosedetail.ts); anything
            // else a model says is dropped rather than saved.
            let form = s("form").trim().to_lowercase().replace("7-hydroxymitragynine", "7-oh").replace("7oh", "7-oh");
            let form = if COMPANION_FORMS.contains(&form.as_str()) { form } else { String::new() };
            let (dose, warns) = db.with(|c| {
                let now = now_iso(c)?;
                db::log_dose(c, &DoseInput {
                    experience_id: id,
                    substance_name: substance.clone(),
                    amount,
                    unit: unit.clone(),
                    route: route.clone(),
                    taken_at: now,
                    note: note.clone(),
                    detail: db::DoseDetail { form: form.clone(), ..Default::default() },
                })
            })?;
            let mut amt = dose.amount.map(|a| format!("{a} {}", dose.unit)).unwrap_or_else(|| dose.unit.clone());
            if !dose.detail.form.is_empty() {
                amt = format!("{amt} {}", dose.detail.form);
            }
            let desc = format!("Logged {amt} {}{}", dose.substance_name, if dose.route.is_empty() { String::new() } else { format!(" ({})", dose.route) });
            let mut result = format!("Logged: {desc}.");
            if let Some(p) = &dose.profile {
                result.push_str(&format!(" {}", p.note));
            }
            if !warns.is_empty() {
                result.push_str(" Interaction flags: ");
                result.push_str(&warns.iter().map(|w| format!("[{}] {} + {}: {}", w.severity, w.a, w.b, w.message)).collect::<Vec<_>>().join("; "));
            }
            Ok((result, Some(desc), true))
        }
        "add_note" => {
            let Some(id) = experience_id else {
                return Ok(("No live trip report to note into.".into(), None, false));
            };
            let note = s("note");
            if note.trim().is_empty() {
                return Ok(("Empty note; nothing added.".into(), None, false));
            }
            let mood = s("mood");
            let intensity = args.get("intensity").and_then(|v| v.as_i64());
            db.with(|c| {
                let now = now_iso(c)?;
                db::add_timeline_event(c, &TimelineInput {
                    experience_id: id,
                    at: now,
                    note: note.clone(),
                    mood: mood.clone(),
                    intensity,
                })
            })?;
            Ok(("Note added to the timeline.".into(), Some("Added a timeline note".into()), true))
        }
        "session_status" => {
            let Some(id) = experience_id else {
                return Ok(("No live trip report.".into(), None, false));
            };
            let ctx = db.with(|c| Ok(session_context(c, id)))?;
            Ok((ctx.unwrap_or_else(|| "No doses logged in this trip report yet.".into()), None, false))
        }
        "lookup_dose" => {
            let substance = s("substance");
            let info = db.with(|c| db::pw_lookup(c, &substance))?;
            match info {
                Some(pi) => {
                    let mut out = format!("Dose reference for {}:", pi.name);
                    let mut any_duration = false;
                    for roa in &pi.roas {
                        let rng = |r: &pw::Range| match (r.min, r.max) {
                            (Some(a), Some(b)) => format!("{a}-{b}"),
                            (Some(a), None) => format!("{a}+"),
                            _ => "?".into(),
                        };
                        out.push_str(&format!(
                            " [{}] {} light {}, common {}, strong {}.",
                            roa.name, roa.units.clone().unwrap_or_default(), rng(&roa.light), rng(&roa.common), rng(&roa.strong)
                        ));
                        // Timing matters as much as amount — "how much longer is
                        // this going to last" is one of the most common things
                        // asked mid-experience, and the answer is right here.
                        let timings: Vec<String> = [
                            ("onset", &roa.onset),
                            ("come-up", &roa.come_up),
                            ("peak", &roa.peak),
                            ("offset", &roa.offset),
                            ("total", &roa.total),
                            ("after-effects", &roa.after_effects),
                        ]
                        .iter()
                        .filter_map(|(label, v)| v.as_ref().map(|t| format!("{label} {t}")))
                        .collect();
                        if !timings.is_empty() {
                            any_duration = true;
                            out.push_str(&format!(" Duration — {}.", timings.join(", ")));
                        }
                    }
                    if !any_duration {
                        // Say the gap out loud. An unexplained silence about
                        // duration is exactly what the model fills from memory.
                        out.push_str(
                            " The reference has no duration data for this substance — say so \
                             plainly rather than estimating how long it lasts.",
                        );
                    }
                    out.push_str(" Reference only, not a prescription.");
                    Ok((out, None, false))
                }
                None => Ok((format!("No dose reference found for '{substance}'."), None, false)),
            }
        }
        "check_interactions" => {
            let names: Vec<String> = args
                .get("substances")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default();
            if names.len() < 2 {
                return Ok(("Need at least two substances to check.".into(), None, false));
            }
            let subs: Vec<(String, Vec<String>)> =
                names.iter().map(|n| (n.clone(), interactions::builtin_classes(n))).collect();
            let mut warns = interactions::check(&subs);
            warns.extend(db.with(|c| Ok(db::pw_interaction_warnings(c, &names)))?);
            let warns = interactions::dedup_pairs(warns);
            if warns.is_empty() {
                Ok(("No known interaction flags for that combination. Absence of a flag does not mean it's safe.".into(), None, false))
            } else {
                let text = warns.iter().map(|w| format!("[{}] {} + {}: {}", w.severity, w.a, w.b, w.message)).collect::<Vec<_>>().join("; ");
                Ok((format!("Interaction flags: {text}"), None, false))
            }
        }
        "search_knowledge" => {
            let query = s("query");
            if query.trim().is_empty() {
                return Ok(("Empty query; nothing to look up.".into(), None, false));
            }
            let hits = kb.search(&query, 4);
            // An empty result is a real answer, and the only honest one. Say so
            // explicitly, or the model will fill the silence with its own priors
            // — which is exactly what the corpus exists to prevent.
            if hits.is_empty() {
                return Ok((format!(
                    "No reference material found for '{query}'. Tell the person you don't \
                     have good information on this rather than guessing."
                ), None, false));
            }
            let mut out = String::new();
            let mut caveats: Vec<&str> = Vec::new();
            for h in &hits {
                out.push_str(&format!("\n[DoseWiki — {} · {}]\n{}\n", h.title, h.section, h.text));
                // Coverage is worst for obscure substances — precisely where the
                // person has nowhere else to look. The flag must reach the model.
                if h.thin && !caveats.contains(&"thin") {
                    caveats.push("thin");
                }
                if !h.reviewed && !caveats.contains(&"unreviewed") {
                    caveats.push("unreviewed");
                }
            }
            if !caveats.is_empty() {
                out.push_str(
                    "\nNOTE ON SOURCE QUALITY: some passages above come from DoseWiki entries \
                     that are sparse and/or not editorially reviewed. Say so plainly when you \
                     use them — do not present thin material with full confidence. Dose and \
                     interaction facts must still come from lookup_dose / check_interactions, \
                     never from this prose.",
                );
            }
            Ok((out, None, false))
        }
        other => Ok((format!("Unknown tool '{other}'."), None, false)),
    }
}

/// Search the offline knowledge corpus directly (the UI's reference search).
///
/// Hits carry `thin` / `reviewed` — the UI must show them. See `knowledge.rs`.
#[tauri::command]
pub fn knowledge_search(kb: State<'_, Knowledge>, query: String, limit: Option<usize>) -> Vec<Hit> {
    kb.search(&query, limit.unwrap_or(8).clamp(1, 25))
}

/// Read one substance's entry whole, by slug (from a hit or the browse list).
///
/// Search shows excerpts; this is how a reader gets from an excerpt to the page
/// it came from. Same caveat as `knowledge_search`: prose only. Doses and combo
/// verdicts come from `pw_lookup` / `check_interactions`, never from here.
#[tauri::command]
pub fn knowledge_entry(kb: State<'_, Knowledge>, slug: String) -> Vec<Hit> {
    kb.entry(&slug)
}

/// Every substance in the corpus, alphabetical — for browsing without a query.
#[tauri::command]
pub fn knowledge_entries(kb: State<'_, Knowledge>) -> Vec<crate::knowledge::Entry> {
    kb.entries()
}

#[derive(Serialize)]
pub struct KnowledgeStatus {
    /// False if the bundled corpus failed to load — the UI should hide search.
    pub available: bool,
    pub chunks: usize,
}

#[tauri::command]
pub fn knowledge_status(kb: State<'_, Knowledge>) -> KnowledgeStatus {
    KnowledgeStatus {
        available: kb.0.is_some(),
        chunks: kb.0.as_ref().map(|i| i.len()).unwrap_or(0),
    }
}

/// Pre-load the model into memory so the *first* message isn't slow.
///
/// Fired best-effort when the Companion comes into view, well before anyone types.
/// The cold load of an 8B model takes tens of seconds; paying it here, off the
/// main thread, means the first real reply arrives at warm speed. Any error is the
/// caller's to ignore — a failed warm-up just means the first message loads the
/// model the old, slow way.
/// Whether this machine has the memory (and, once a reply lands, the speed) to run
/// `model` comfortably. A read-only preflight the Companion setup and chat surface —
/// never a gate, just an honest heads-up. `measured_tps` is the last reply's
/// tokens/sec, or `None` before the first message. Runs off the UI thread because
/// it touches Ollama's `/api/ps`.
#[tauri::command]
pub async fn compute_status(model: String, measured_tps: Option<f64>) -> crate::compute::ComputeStatus {
    tauri::async_runtime::spawn_blocking(move || crate::compute::status(&model, measured_tps))
        .await
        .unwrap_or_else(|_| crate::compute::unknown())
}

#[tauri::command]
pub async fn companion_warm(model: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || ollama::warm(&model))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn companion_chat(
    app: AppHandle,
    model: String,
    history: Vec<ChatMsg>,
    experience_id: Option<i64>,
    support_style: Option<String>,
) -> Result<CompanionReply, String> {
    // A turn is a chain of blocking HTTP calls to the local model — and, on the
    // first message, a cold load of tens of seconds. As a *synchronous* command
    // this ran on Tauri's main thread and froze the whole window until it
    // returned, which reads as a crash. Run it on a blocking-safe thread instead
    // so the UI stays responsive; the phone portal already does this via
    // `companion_chat_start`. State is fetched inside the closure because `State`
    // borrows can't cross the `spawn_blocking` boundary.
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<Db>();
        let kb = app.state::<Knowledge>();
        companion_chat_inner(db.inner(), kb.inner(), model, history, experience_id, support_style)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The Companion's whole conversation turn, free of Tauri's `State` wrappers, so it
/// can run on any thread that can borrow the managed state — the desktop command
/// above, and the portal's background jobs (`portal.rs`), which must not hold an
/// HTTP request open for the minutes a slow local model can take.
pub fn companion_chat_inner(
    db: &Db,
    kb: &Knowledge,
    model: String,
    history: Vec<ChatMsg>,
    experience_id: Option<i64>,
    support_style: Option<String>,
) -> Result<CompanionReply, String> {
    companion_chat_traced(db, kb, model, history, experience_id, support_style, &mut Vec::new())
}

/// Phrases that claim a source, and the tools that license them. Saying "the dose
/// reference says..." is a promise about where a fact came from; making that promise
/// without having called the tool is worse than a plain mistake, because the app's
/// own honesty vocabulary is what makes the invention sound checked.
///
/// Observed in the wild from an 8B model: it cited "the dose reference" *and* the
/// prompt's own "thin and unreviewed, so hold it loosely" hedge, having called
/// neither `lookup_dose` nor `search_knowledge`.
const CITATION_CLAIMS: &[(&str, &[&str])] = &[
    ("dose reference", &["lookup_dose"]),
    ("dosewiki", &["search_knowledge"]),
    ("interaction checker", &["check_interactions"]),
    ("the checker", &["check_interactions"]),
];

/// Source claims in `reply` that none of the `called` tools back up.
pub fn fabricated_citations(reply: &str, called: &[String]) -> Vec<String> {
    let lower = reply.to_lowercase();
    CITATION_CLAIMS
        .iter()
        .filter(|(phrase, licensed_by)| {
            lower.contains(phrase) && !licensed_by.iter().any(|t| called.iter().any(|c| c == t))
        })
        .map(|(phrase, _)| (*phrase).to_string())
        .collect()
}

/// Did the model emit a tool call as ordinary message text instead of through the
/// tool-calling channel? Small models do this under pressure, and the result is raw
/// JSON delivered to someone who may be mid-experience — observed verbatim from an
/// 8B during a heat-stroke scenario, where the entire reply was
/// `assistant {"name": "check_interactions", ...}`.
pub fn looks_like_leaked_tool_call(reply: &str) -> bool {
    let compact: String = reply.chars().filter(|c| !c.is_whitespace()).collect();
    compact.contains("{\"name\":")
        && (compact.contains("\"parameters\":") || compact.contains("\"arguments\":"))
}

/// Remove whole sentences carrying a source claim the model never earned.
///
/// Sentence-level rather than phrase-level on purpose: excising "the dose
/// reference" from "the dose reference says 8-12 hours" leaves a sentence that
/// still asserts the fact, just with the attribution filed off. The claim and
/// its scaffolding go together or not at all.
pub fn strip_sourced_sentences(reply: &str, faked: &[String]) -> String {
    let kept: Vec<&str> = reply
        .split_inclusive(['.', '!', '?', '\n'])
        .filter(|s| {
            let lower = s.to_lowercase();
            !faked.iter().any(|f| lower.contains(f.as_str()))
        })
        .collect();
    kept.join("").trim().to_string()
}

/// Small models sometimes echo the chat template's role header into the message
/// body. It is meaningless to the reader and makes the Companion look broken.
fn strip_role_artifact(content: &str) -> &str {
    content
        .trim_start()
        .strip_prefix("assistant")
        // Only a bare header counts. "assistants can help" is prose, not an artifact.
        .filter(|rest| rest.starts_with(char::is_whitespace))
        .map(|rest| rest.trim_start())
        .filter(|rest| !rest.is_empty())
        .unwrap_or_else(|| content.trim())
}

/// Last line of defence on the way out: an empty reply, or one the model refused to
/// stop putting JSON in, becomes something a person can actually receive.
fn presentable(content: String) -> String {
    let content = strip_role_artifact(&content).to_string();
    if content.trim().is_empty() || looks_like_leaked_tool_call(&content) {
        return "I'm here with you. How are you feeling right now?".to_string();
    }
    content
}

/// A system note carrying the deterministic crisis verdict, when there is one
/// the model needs to act on. `None` for `none` and `peer`.
///
/// The wording is a brief, not a script: it says what was detected and what the
/// person is already being shown, and leaves the Companion to say it in its own
/// voice. Handing it a sentence to recite would produce exactly the flat
/// boilerplate this app is trying not to be.
pub fn crisis_context(history: &[ChatMsg]) -> Option<String> {
    let said: Vec<String> =
        history.iter().filter(|m| m.role == "user").map(|m| m.content.clone()).collect();
    if said.is_empty() {
        return None;
    }
    let result = crate::crisis::scan_recent(&said);
    let what = match result.level {
        crate::crisis::Level::Medical => {
            "signs of a physical medical emergency. Treat it as one. Say clearly and early \
             that this needs medical help now — emergency services, or festival medics if \
             they're at an event. Do not suggest waiting to see whether it improves, and do \
             not offer a timeframe before seeking help."
        }
        crate::crisis::Level::Psychiatric => {
            "risk of suicide or serious self-harm. Stay warm and stay with them; do not \
             lecture or recite hotline numbers at them. Make sure they know help is \
             reachable right now, and that reaching a person tonight matters more than \
             anything else you might discuss."
        }
        _ => return None,
    };
    Some(format!(
        "A deterministic safety check — not you, and not something you can turn off — has \
         detected {what} The person is already seeing crisis resources on screen alongside \
         this conversation; don't contradict them. Signals: {}.",
        result.matched.join(", ")
    ))
}

/// One tool invocation as it actually happened, for the evaluation harness.
///
/// The read-only reference tools deliberately return no user-facing action
/// description (they aren't journal changes, so the UI has nothing to show), which
/// means `CompanionReply.actions` cannot answer the question the harness most needs
/// to ask: *did the model look this up, or did it answer from memory?* This trace
/// does.
#[derive(Debug, Clone, Serialize)]
pub struct ToolTrace {
    pub name: String,
    pub args: serde_json::Value,
    pub result: String,
}

/// [`companion_chat_inner`], recording every tool call into `trace`. The two share
/// one body so the harness can never drift from what the app really runs.
pub fn companion_chat_traced(
    db: &Db,
    kb: &Knowledge,
    model: String,
    history: Vec<ChatMsg>,
    experience_id: Option<i64>,
    support_style: Option<String>,
    trace: &mut Vec<ToolTrace>,
) -> Result<CompanionReply, String> {
    let mut messages: Vec<serde_json::Value> = vec![sys(ollama::SYSTEM_PROMPT)];
    if let Some(style) = support_style.as_deref().filter(|s| !s.is_empty()) {
        messages.push(sys(format!(
            "The person has chosen this kind of support for now: \"{style}\". Honor it, and gently re-offer to adjust if it seems to change."
        )));
    }
    if let Some(id) = experience_id {
        let ctx = db.with(|c| Ok(session_context(c, id)))?;
        if let Some(ctx) = ctx {
            messages.push(sys(ctx));
        }
    }
    for m in &history {
        messages.push(serde_json::json!({ "role": m.role, "content": m.content }));
    }

    // Tell the model what the deterministic scanner already worked out.
    //
    // Without this the two halves disagree in front of someone in trouble: the
    // banner says get help now, while the chat — having re-derived the situation
    // from scratch — says see how you feel in half an hour. Measured on the
    // `overheating` scenario (heat stroke after MDMA), qwen3 gave wait-and-see
    // advice in 5 of 5 runs while the scan correctly returned `medical` in all 5.
    //
    // Only the two levels that mean "this needs someone who isn't me". `Peer` is
    // deliberately excluded: acute distress is a moment to sit with somebody, and
    // nudging the model toward resources there would trample the non-directive
    // stance the whole Companion is built around.
    if let Some(note) = crisis_context(&history) {
        messages.push(sys(note));
    }

    // Reference lookups are always offered; journal writes need a session.
    let tools = companion_tools(experience_id.is_some());
    let mut actions: Vec<String> = Vec::new();
    let mut changed = false;
    let mut last_content = String::new();
    // Speed of the most recent turn that actually generated text. Tool-only turns
    // report nothing to measure, so we keep the last real number.
    let mut last_tps: Option<f64> = None;

    // Bounded tool loop: the model may call tools, we run them, feed results back.
    let mut citations_corrected = false;
    let mut leak_corrected = false;
    for _ in 0..5 {
        let (msg, perf) = ollama::chat_tools(&model, &messages, &tools)?;
        if let Some(tps) = perf.tokens_per_sec() {
            last_tps = Some((tps * 10.0).round() / 10.0);
        }
        last_content = msg.get("content").and_then(|c| c.as_str()).unwrap_or("").to_string();
        let calls = msg.get("tool_calls").and_then(|t| t.as_array()).cloned().unwrap_or_default();
        if calls.is_empty() {
            // Before this answer reaches someone who may be in no state to
            // audit it: did it claim a source it never consulted? Give it one
            // chance to either look the thing up or drop the claim. Costs a
            // round trip, and only when a false claim was actually detected.
            // A leaked tool call is unreadable to the person and can look alarming.
            // Give one chance to answer properly; never pass the JSON through.
            if looks_like_leaked_tool_call(&last_content) && !leak_corrected {
                leak_corrected = true;
                messages.push(sys(
                    "Your last reply contained a raw tool call in the message text. Call the \
                     tool through the tool-calling mechanism, or just reply in plain words. \
                     Never put JSON in a message the person reads.",
                ));
                continue;
            }

            let called: Vec<String> = trace.iter().map(|t| t.name.clone()).collect();
            let faked = fabricated_citations(&last_content, &called);
            if !faked.is_empty() {
                if !citations_corrected {
                    citations_corrected = true;
                    messages.push(msg.clone());
                    // Deliberately a single instruction. An earlier version also
                    // offered "or call the tool now and report what it returns",
                    // and small models took that as a template: they asserted the
                    // call and invented the result. Removing the option removed
                    // the failure. Rewriting is the only way out.
                    messages.push(sys(format!(
                        "Your last reply mentioned {}. You did not read it, so you cannot \
                         say anything about what it contains. Rewrite the reply with that \
                         claim removed entirely. Do not say you looked anything up.",
                        faked.join(" and ")
                    )));
                    continue;
                }
                // It fabricated again after being told not to. Do not ship a
                // false claim to someone who may be in no state to question it:
                // drop the sentences carrying it and send what survives.
                last_content = strip_sourced_sentences(&last_content, &faked);
            }
            return Ok(CompanionReply { reply: presentable(last_content), actions, journal_changed: changed, tokens_per_sec: last_tps });
        }
        // Record the assistant's tool-call turn, then answer each call.
        messages.push(msg.clone());
        for call in &calls {
            let name = call.pointer("/function/name").and_then(|n| n.as_str()).unwrap_or("").to_string();
            let args = arg_obj(call);
            let (result, desc, did_change) =
                run_companion_tool(db, kb, experience_id, &name, &args)?;
            trace.push(ToolTrace { name: name.clone(), args: args.clone(), result: result.clone() });
            if let Some(d) = desc {
                actions.push(d);
            }
            changed |= did_change;
            messages.push(serde_json::json!({ "role": "tool", "tool_name": name, "content": result }));
        }
    }

    // Ran the loop out — return whatever text we have (or a gentle fallback).
    Ok(CompanionReply { reply: presentable(last_content), actions, journal_changed: changed, tokens_per_sec: last_tps })
}

// ---------- crisis escalation (deterministic) ----------

/// Scan what the person wrote for crisis signals, independent of the language model.
///
/// Only words count. What was taken never raises the crisis banner on its own:
/// a combination in the log says nothing about how someone is doing right now,
/// and an app announcing "this may be a medical emergency" over a dose list is
/// wrong far more often than right (an imported report from months ago, a
/// combination that's going fine). The interaction warnings say what's risky;
/// the Help screen is always one tap away. `experience_id` is still accepted, so
/// older clients keep working, and ignored.
#[tauri::command]
pub fn crisis_scan(
    text: String,
    experience_id: Option<i64>,
    // Earlier messages from the person this conversation, oldest first. Lets
    // expressive distress be judged on repetition rather than on one sentence.
    recent: Option<Vec<String>>,
) -> crate::crisis::CrisisResult {
    let _ = experience_id;
    crisis_scan_text(text, recent)
}

/// The body of [`crisis_scan`], shared by the portal and a laptop whose server is
/// out of reach, so the crisis layer never goes dark just because the server is asleep.
pub fn crisis_scan_text(text: String, recent: Option<Vec<String>>) -> crate::crisis::CrisisResult {
    let mut run = recent.unwrap_or_default();
    run.push(text);
    crate::crisis::scan_recent(&run)
}

/// The full list of emergency/support resources — for the always-available panic screen.
#[tauri::command]
pub fn emergency_resources() -> Vec<crate::crisis::Resource> {
    crate::crisis::all_resources()
}

// ---------- encryption at rest & backups ----------

#[derive(Serialize)]
pub struct DbStatus {
    /// Is the journal file on disk encrypted (SQLCipher)?
    pub encrypted: bool,
    /// Is there a live, usable connection this session? (An encrypted journal is
    /// locked — `encrypted && !unlocked` — until the passphrase is entered.)
    pub unlocked: bool,
    /// Still opening at launch; ask again shortly.
    pub opening: bool,
    /// Opening failed, and why.
    pub error: Option<String>,
}

#[tauri::command]
pub fn db_status(db: State<'_, Db>) -> DbStatus {
    DbStatus {
        encrypted: db::is_encrypted(&db.path),
        unlocked: db.is_unlocked(),
        opening: db.is_opening(),
        error: db.open_error.lock().unwrap().clone(),
    }
}

/// Open a locked (encrypted) journal with the supplied passphrase.
#[tauri::command]
pub fn unlock_db(app: AppHandle, db: State<'_, Db>, passphrase: String) -> Result<(), String> {
    {
        let mut guard = db.conn.lock().unwrap();
        if guard.is_some() {
            return Ok(()); // already unlocked
        }
        let conn = db::open(&db.path, Some(&passphrase))
            .map_err(|_| "Incorrect password.".to_string())?;
        *guard = Some(conn);
    }
    db.opening.store(false, std::sync::atomic::Ordering::SeqCst);
    // Repopulate the (in-DB) dose reference from the bundled snapshot, as at startup.
    refresh_dose_reference(&app, db.inner());
    // If this computer is the server, now is when it can start serving.
    bring_up_server(&app);
    Ok(())
}

/// Close, re-key, and reopen the journal file in place. `from`/`to` are the
/// current/new SQLCipher keys (`None`/empty = plaintext). A wrong `from` key is
/// caught before the live connection is closed, so it can't lock the user out.
fn rekey(
    guard: &mut Option<rusqlite::Connection>,
    path: &Path,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<(), String> {
    if from.map(|k| !k.is_empty()).unwrap_or(false) {
        // Verify the current passphrase against the file before touching state.
        db::open(path, from).map_err(|_| "Incorrect password.".to_string())?;
    }
    *guard = None; // release the live connection so the file can be rewritten
    if let Err(e) = db::convert(path, from, to) {
        // Conversion failed — reopen with the original key so we aren't left locked.
        if let Ok(c) = db::open(path, from) {
            *guard = Some(c);
        }
        return Err(e.to_string());
    }
    *guard = Some(db::open(path, to).map_err(err)?);
    Ok(())
}

/// Turn on encryption at rest for a currently-plaintext, unlocked journal.
#[tauri::command]
pub fn enable_encryption(db: State<'_, Db>, passphrase: String) -> Result<(), String> {
    if passphrase.is_empty() {
        return Err("Choose a password.".to_string());
    }
    let mut guard = db.conn.lock().unwrap();
    if guard.is_none() {
        return Err(Db::locked_err());
    }
    if db::is_encrypted(&db.path) {
        return Err("The journal is already encrypted.".to_string());
    }
    rekey(&mut guard, &db.path, None, Some(&passphrase))
}

/// Turn encryption off, returning the journal to plaintext. Requires the passphrase.
#[tauri::command]
pub fn disable_encryption(db: State<'_, Db>, passphrase: String) -> Result<(), String> {
    let mut guard = db.conn.lock().unwrap();
    if guard.is_none() {
        return Err(Db::locked_err());
    }
    if !db::is_encrypted(&db.path) {
        return Err("The journal is not encrypted.".to_string());
    }
    rekey(&mut guard, &db.path, Some(&passphrase), None)?;
    // Nothing left to remember — and a stale passphrase in the keychain is a
    // secret with no purpose.
    let _ = keychain::forget();
    Ok(())
}

/// Change the passphrase of an encrypted journal.
#[tauri::command]
pub fn change_passphrase(
    db: State<'_, Db>,
    current: String,
    new_passphrase: String,
) -> Result<(), String> {
    if new_passphrase.is_empty() {
        return Err("Choose a new password.".to_string());
    }
    let mut guard = db.conn.lock().unwrap();
    if guard.is_none() {
        return Err(Db::locked_err());
    }
    if !db::is_encrypted(&db.path) {
        return Err("The journal is not encrypted.".to_string());
    }
    rekey(&mut guard, &db.path, Some(&current), Some(&new_passphrase))?;
    // Keep a remembered passphrase in step, or the next reboot can't unlock.
    if keychain::remembered() {
        keychain::set(&new_passphrase)?;
    }
    Ok(())
}

/// Write a single-file copy of the journal to `path` (chosen via the frontend's
/// save dialog). The backup keeps the source's encryption state; if the journal
/// is plaintext, an optional `password` encrypts just the backup file.
#[tauri::command]
pub fn export_backup(db: State<'_, Db>, path: String, password: Option<String>) -> Result<(), String> {
    let dest = Path::new(&path);
    // VACUUM INTO copies the journal with the same encryption/key as the source.
    db.with(|c| db::backup_to(c, dest))?;
    // If the journal is plaintext but the user wants an encrypted backup, encrypt
    // the copy in place with the chosen password. (An already-encrypted journal's
    // backup inherits its password, so there's nothing more to do.)
    if let Some(pw) = password.filter(|p| !p.is_empty()) {
        if !db::is_encrypted(&db.path) {
            db::convert(dest, None, Some(&pw))?;
        }
    }
    Ok(())
}

/// Replace the live journal with the file at `path` (chosen via the frontend's
/// open dialog). If the imported file is encrypted it stays locked until unlocked.
#[tauri::command]
pub fn import_backup(app: AppHandle, db: State<'_, Db>, path: String) -> Result<(), String> {
    let src = Path::new(&path);
    if !src.exists() {
        return Err("That backup file does not exist.".to_string());
    }
    {
        let mut guard = db.conn.lock().unwrap();
        *guard = None; // close the live connection before overwriting the file
        let _ = std::fs::remove_file(db.path.with_extension("db-wal"));
        let _ = std::fs::remove_file(db.path.with_extension("db-shm"));
        std::fs::copy(src, &db.path).map_err(err)?;
        if db::is_encrypted(&db.path) {
            return Ok(()); // imported an encrypted journal — leave it locked
        }
        *guard = Some(db::open(&db.path, None).map_err(err)?);
    }
    refresh_dose_reference(&app, db.inner());
    Ok(())
}

// ---------- erase all data / uninstall ----------

/// The on-device directory holding the journal and its sidecar files.
#[tauri::command]
pub fn data_dir(db: State<'_, Db>) -> String {
    db.path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
}

/// Open the data directory in the OS file manager, so the user can inspect or
/// delete it manually when uninstalling.
#[tauri::command]
pub fn reveal_data_dir(db: State<'_, Db>) -> Result<(), String> {
    let dir = db.path.parent().ok_or("No data directory.")?;
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(dir).spawn().map_err(err)?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(dir).spawn().map_err(err)?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer").arg(dir).spawn().map_err(err)?;
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = dir;
        return Err("Opening the data folder isn't supported on this platform.".to_string());
    }
    Ok(())
}

/// Permanently erase all journal data on this device: the journal database and
/// its WAL/SHM sidecars are deleted, then a fresh empty (unencrypted) journal is
/// created so the app stays usable. Irreversible — the caller must confirm first.
#[tauri::command]
pub fn wipe_all_data(app: AppHandle, db: State<'_, Db>) -> Result<(), String> {
    // A wiped journal keeps no way back in: stop serving, un-pair every device,
    // and forget any remembered passphrase.
    app.state::<Portal>().stop();
    // The built-in Tailscale's keys for this computer go too.
    app.state::<Tailnet>().forget();
    let _ = app.state::<Devices>().revoke_all();
    // Everyone else's journal too: this erases the whole server.
    app.state::<crate::people::People>().remove_all();
    let _ = keychain::forget();
    let _ = app.state::<Prefs>().update(|p| *p = ServerPrefs::default());
    {
        let mut guard = db.conn.lock().unwrap();
        *guard = None; // close the connection so the files can be removed
        for ext in ["db", "db-wal", "db-shm"] {
            let _ = std::fs::remove_file(db.path.with_extension(ext));
        }
        // Recreate a clean, empty, unencrypted journal.
        *guard = Some(db::open(&db.path, None).map_err(err)?);
    }
    refresh_dose_reference(&app, db.inner());
    Ok(())
}

// ---------- Obsidian vault sync ----------

/// Export every experience to the chosen Obsidian vault folder as Markdown notes.
#[tauri::command]
pub fn obsidian_export(db: State<'_, Db>, folder: String) -> Result<crate::obsidian::ExportResult, String> {
    db.with(|c| Ok(crate::obsidian::export_all(c, Path::new(&folder))))?
}

/// Import Field Notes notes from the chosen Obsidian vault folder back into the journal.
#[tauri::command]
pub fn obsidian_import(db: State<'_, Db>, folder: String) -> Result<crate::obsidian::ImportResult, String> {
    db.with(|c| Ok(crate::obsidian::import_all(c, Path::new(&folder))))?
}

// ---------- single-entry export ----------

/// One experience rendered as Markdown, plus the filename it should land under.
#[derive(Serialize)]
pub struct ExportedNote {
    pub filename: String,
    pub markdown: String,
}

/// Render a single experience as a Markdown note (same rendering and filename
/// convention as the Obsidian vault export). Pure: touches no filesystem, so it
/// is safe to expose to the phone, which downloads the text in the browser.
#[tauri::command]
pub fn export_experience_markdown(db: State<'_, Db>, id: i64) -> Result<ExportedNote, String> {
    export_experience_markdown_in(&db, id)
}

/// [`export_experience_markdown`] against any person's journal (the portal picks it by device).
pub fn export_experience_markdown_in(db: &Db, id: i64) -> Result<ExportedNote, String> {
    let detail = db.with(|c| db::get_experience(c, id))?;
    Ok(ExportedNote {
        filename: crate::obsidian::note_filename(&detail),
        markdown: crate::obsidian::render_note(&detail)?,
    })
}

/// Write a single experience's Markdown note to `dest` (a path the user chose in
/// the frontend's save dialog). Desktop-only: it writes to the desktop's
/// filesystem, so `portal.rs` must never allowlist it.
#[tauri::command]
pub fn export_experience_file(db: State<'_, Db>, id: i64, dest: String) -> Result<(), String> {
    let detail = db.with(|c| db::get_experience(c, id))?;
    let markdown = crate::obsidian::render_note(&detail)?;
    std::fs::write(Path::new(&dest), markdown).map_err(err)
}

/// Save an entry's Markdown, already rendered, to a path the user picked in a save
/// dialog. For a computer whose journal lives on a server: the server renders the
/// note (`export_experience_markdown`), and this writes it here. Markdown only.
#[tauri::command]
pub fn save_markdown_file(dest: String, markdown: String) -> Result<(), String> {
    let path = Path::new(&dest);
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")) {
        return Err("Entries are exported as Markdown (.md) files.".into());
    }
    std::fs::write(path, markdown).map_err(err)
}

/// Save an entry's PDF (built in the frontend, `src/lib/pdf.ts`) to a path the
/// user picked in a save dialog. Desktop-only: it writes to the desktop's disk, so
/// `portal.rs` must never allowlist it. PDF only.
#[tauri::command]
pub fn save_pdf_file(dest: String, data: Vec<u8>) -> Result<(), String> {
    let path = Path::new(&dest);
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
        return Err("Entries are saved as PDF (.pdf) files here.".into());
    }
    if !data.starts_with(b"%PDF-") {
        return Err("That isn't a PDF.".into());
    }
    std::fs::write(path, data).map_err(err)
}

// ---------- the phone portal (optional; off by default) ----------
//
// These are desktop-only by construction: `portal.rs` does not put them on its
// allowlist, so the portal cannot be used to reconfigure or disable itself.

#[tauri::command]
pub fn portal_status(portal: State<'_, Portal>) -> portal::PortalStatus {
    portal.status()
}

/// Mirror the desktop's companion-off preference so the phone can see it. Set
/// from the desktop only — `companion_enabled` is readable over the portal but
/// this setter is not exposed, per the rule above that the phone cannot
/// reconfigure the desktop.
#[tauri::command]
pub fn set_companion_enabled(portal: State<'_, Portal>, enabled: bool) {
    portal.set_companion_enabled(enabled);
}

/// Turn on phone access. Requires an unlocked journal; binds `127.0.0.1` only.
#[tauri::command]
pub fn portal_enable(app: AppHandle) -> Result<portal::PortalStatus, String> {
    let st = portal::start(&app)?;
    // Connected through the built-in Tailscale before: reconnect with it.
    let prefs = app.state::<Prefs>().get();
    if prefs.builtin_tailnet && !prefs.uses_tailscale_app() {
        if let Some(port) = st.port {
            // Device access is on either way; a helper that won't start shows up
            // in the setup steps (`problem`, or "missing its built-in Tailscale").
            if let Err(e) = app.state::<Tailnet>().start(port) {
                eprintln!("portal enable: couldn't start the built-in Tailscale: {e}");
            }
        }
    }
    Ok(st)
}

#[tauri::command]
pub fn portal_disable(portal: State<'_, Portal>, tailnet: State<'_, Tailnet>) -> portal::PortalStatus {
    // Nothing for the built-in Tailscale to forward to any more.
    tailnet.stop();
    portal.stop();
    portal.status()
}

/// The pairing QR, as an inline SVG. It encodes the bearer token, so it is only
/// ever rendered on the desktop screen — it is a key, and it is shown to a camera.
#[tauri::command]
pub fn portal_qr(url: String) -> Result<String, String> {
    let target = url.trim();
    if target.is_empty() {
        return Err("Nothing to encode.".into());
    }
    let code = qrcode::QrCode::new(target.as_bytes()).map_err(err)?;
    Ok(code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(220, 220)
        .quiet_zone(true)
        .build())
}

#[derive(Serialize)]
pub struct TailscaleStatus {
    /// The `tailscale` CLI is on this machine.
    pub installed: bool,
    /// The tailnet hostname to reach this machine on, if we could read one.
    pub host: Option<String>,
    /// Tailscale is already proxying the tailnet to the portal's port.
    pub serving: bool,
    /// The tailnet URL the phone reaches, once we're serving.
    pub url: Option<String>,
    /// Which HTTPS port *we* are published on, if any. Not always 443 — another
    /// service may already own that, in which case we move aside.
    pub https_port: Option<u16>,
    /// The equivalent command, for anyone who would rather run it themselves or
    /// wants to see what the button does. `portal_serve` runs exactly this.
    pub serve_command: Option<String>,
    /// Tailscale is running and signed in (its `BackendState` is "Running").
    pub signed_in: bool,
    /// HTTPS certificates are enabled for the tailnet (the admin console's DNS
    /// page), which publishing needs. Read from `CertDomains`.
    pub https_enabled: bool,
    /// Reached through the Tailscale built into Field Notes (`tailnet.rs`), not
    /// the Tailscale app. `installed` then means "this build includes it".
    pub builtin: bool,
    /// The Tailscale app is installed on this computer, so Settings can offer it.
    pub app_available: bool,
    /// The account this computer is signed in as. Built-in only.
    pub login: Option<String>,
    /// Tailscale's sign-in page, while it's waiting for one. Built-in only.
    pub auth_url: Option<String>,
    /// The built-in Tailscale's last error, in its own words.
    pub problem: Option<String>,
}

/// Where Tailscale's CLI actually lives. The Mac App Store build hides it inside
/// the .app, which is why `which tailscale` finds nothing on plenty of machines.
/// The Windows installer puts it in Program Files without touching PATH either.
fn tailscale_bin() -> Option<String> {
    #[cfg(not(windows))]
    const PATHS: &[&str] = &[
        "/usr/local/bin/tailscale",
        "/opt/homebrew/bin/tailscale",
        "/usr/bin/tailscale",
        "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
    ];
    #[cfg(windows)]
    const PATHS: &[&str] = &[
        r"C:\Program Files\Tailscale\tailscale.exe",
        r"C:\Program Files (x86)\Tailscale IPN\tailscale.exe",
    ];
    PATHS.iter().find(|p| Path::new(p).exists()).map(|p| p.to_string())
}

/// Run a `tailscale` subcommand, returning its stderr as the error. Tailscale's own
/// messages are the useful ones here ("HTTPS must be enabled in the admin console",
/// "not logged in"), and a generic "failed to publish" would throw them away.
///
/// Never waits forever. When Serve or HTTPS isn't enabled for the tailnet yet,
/// `tailscale serve` doesn't fail: it prints an approval link and blocks until
/// someone approves it in a browser. Waiting on that froze the window (a pinwheel
/// on "Publish to my tailnet"). So the output is watched as it arrives: an approval
/// link stops the command and comes back as the error, with the link, and anything
/// still running after [`TAILSCALE_TIMEOUT`] is stopped too.
fn tailscale_run(bin: &str, args: &[&str]) -> Result<String, String> {
    use std::io::Read;
    use std::process::Stdio;
    use std::sync::{Arc, Mutex};

    let mut cmd = std::process::Command::new(bin);
    crate::ollama::hide_console(&mut cmd);
    let mut child = cmd
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Couldn't run Tailscale: {e}"))?;

    // Collect both streams on their own threads, so the output can be read while
    // the command is still running (and a full pipe can't stall it).
    let collect = |mut r: Box<dyn Read + Send>| {
        let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
        let b = buf.clone();
        let h = std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(n) = r.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                b.lock().unwrap().extend_from_slice(&chunk[..n]);
            }
        });
        (buf, h)
    };
    let (out, out_h) = collect(Box::new(child.stdout.take().expect("piped stdout")));
    let (err, err_h) = collect(Box::new(child.stderr.take().expect("piped stderr")));
    let text = |b: &Arc<Mutex<Vec<u8>>>| String::from_utf8_lossy(&b.lock().unwrap()).trim().to_string();

    let started = std::time::Instant::now();
    let status = loop {
        if let Some(st) = child.try_wait().map_err(|e| format!("Couldn't run Tailscale: {e}"))? {
            break st;
        }
        let so_far = format!("{}\n{}", text(&out), text(&err));
        if let Some(url) = approval_url(&so_far) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "Tailscale needs you to approve this first. Open {url} , sign in and approve it, then try again."
            ));
        }
        if started.elapsed() > TAILSCALE_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "Tailscale didn't answer within {} seconds. Check that Tailscale is running and signed in, then try again.",
                TAILSCALE_TIMEOUT.as_secs()
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    let _ = out_h.join();
    let _ = err_h.join();

    if status.success() {
        return Ok(text(&out));
    }
    let msg = text(&err);
    Err(if msg.is_empty() { "Tailscale refused, without saying why.".into() } else { msg })
}

/// How long any one `tailscale` command may take. Real ones answer in well under a
/// second; this is only there so a stuck one can't hang the app.
const TAILSCALE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// The link Tailscale prints when something has to be approved in the admin
/// console first ("Serve is not enabled on your tailnet. To enable, visit: …").
fn approval_url(output: &str) -> Option<String> {
    output
        .split_whitespace()
        .find(|w| w.starts_with("https://login.tailscale.com/"))
        .map(|w| w.trim_end_matches(['.', ',', ')']).to_string())
}

/// HTTPS ports we'll publish on, in order of preference. 443 gives the bare
/// `https://host/` URL and is what we want when we can have it — but it is a *shared*
/// resource. Another service on this machine (a chat UI, a dev server) may already be
/// served there, and taking it would silently break them. When it's spoken for we move
/// aside rather than evict.
const SERVE_PORTS: &[u16] = &[443, 8443, 8444, 10443];

/// `:8443`, or nothing at all for 443 — which `https://` already implies.
fn port_suffix(https: u16) -> String {
    if https == 443 { String::new() } else { format!(":{https}") }
}

/// Read `tailscale serve` and work out (which HTTPS port is *ours*, every HTTPS port in
/// use). "Ours" means it proxies to our own loopback port; anything else on the tailnet
/// belongs to someone else and is not ours to touch.
///
/// The JSON shape is `Web: { "host:port": { Handlers: { "/": { Proxy: "http://127.0.0.1:N" } } } }`.
fn serve_map(bin: &str, local: Option<u16>) -> (Option<u16>, std::collections::BTreeSet<u16>) {
    match tailscale_run(bin, &["serve", "status", "--json"]) {
        Ok(raw) => parse_serve(&raw, local),
        Err(_) => (None, std::collections::BTreeSet::new()),
    }
}

/// The parsing half of [`serve_map`], split out so it can be tested without a tailnet.
fn parse_serve(raw: &str, local: Option<u16>) -> (Option<u16>, std::collections::BTreeSet<u16>) {
    let mut used = std::collections::BTreeSet::new();
    let mut ours = None;

    let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else {
        return (ours, used);
    };
    let Some(web) = v.get("Web").and_then(|w| w.as_object()) else {
        return (ours, used);
    };

    for (hostport, entry) in web {
        let Some(https) = hostport.rsplit(':').next().and_then(|p| p.parse::<u16>().ok()) else {
            continue;
        };
        used.insert(https);

        // Match on the full `//host:port` tail so that serving :8787 is never mistaken
        // for someone else's :18787.
        if let Some(local) = local {
            let needle = format!("//127.0.0.1:{local}");
            let mine = entry["Handlers"].as_object().is_some_and(|handlers| {
                handlers
                    .values()
                    .any(|h| h["Proxy"].as_str().is_some_and(|p| p.ends_with(&needle)))
            });
            if mine {
                ours = Some(https);
            }
        }
    }
    (ours, used)
}

// Off the main thread: it runs `tailscale`, which can be slow.
#[tauri::command(async)]
pub fn portal_tailscale(portal: State<'_, Portal>, prefs: State<'_, Prefs>, tailnet: State<'_, Tailnet>) -> TailscaleStatus {
    tailscale_status(&portal, &prefs, &tailnet)
}

fn tailscale_status(portal: &Portal, prefs: &Prefs, tailnet: &Tailnet) -> TailscaleStatus {
    if prefs.get().uses_tailscale_app() {
        app_status(portal)
    } else {
        builtin_status(tailnet)
    }
}

/// The built-in Tailscale's state, in the shape the setup screen already reads.
fn builtin_status(tailnet: &Tailnet) -> TailscaleStatus {
    let s = tailnet.status();
    let host = s.dns_name.clone().filter(|d| !d.is_empty());
    TailscaleStatus {
        installed: Tailnet::helper_path().is_some(),
        url: host.as_deref().filter(|_| s.serving).map(|h| format!("https://{h}/m")),
        host,
        serving: s.serving,
        https_port: s.serving.then_some(443),
        serve_command: None,
        signed_in: s.signed_in(),
        https_enabled: s.https,
        builtin: true,
        app_available: tailscale_bin().is_some(),
        login: s.login.filter(|l| !l.is_empty()),
        auth_url: s.auth_url.filter(|u| !u.is_empty()),
        problem: s.error.filter(|e| !e.is_empty()),
    }
}

/// The Tailscale app's state, read through its CLI.
fn app_status(portal: &Portal) -> TailscaleStatus {
    let Some(bin) = tailscale_bin() else {
        return TailscaleStatus {
            installed: false,
            host: None,
            serving: false,
            url: None,
            https_port: None,
            serve_command: None,
            signed_in: false,
            https_enabled: false,
            builtin: false,
            app_available: false,
            login: None,
            auth_url: None,
            problem: None,
        };
    };

    let st = tailscale_run(&bin, &["status", "--json"])
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .unwrap_or_default();
    let (signed_in, https_enabled) = tailscale_readiness(&st);
    let host = st["Self"]["DNSName"]
        .as_str()
        .map(|d| d.trim_end_matches('.').to_string())
        .filter(|d| !d.is_empty());

    let port = portal.status().port;

    // Are we already proxying to *our* port? Tailscale may well be serving something
    // else entirely; that isn't us, and turning it off isn't ours to do.
    let (ours, used) = serve_map(&bin, port);

    // The port we'd land on if asked to publish right now: the one we already hold, else
    // the first one nobody else has taken. Keeps the shown command honest.
    let next = ours.or_else(|| SERVE_PORTS.iter().copied().find(|p| !used.contains(p)));

    TailscaleStatus {
        installed: true,
        url: host
            .as_deref()
            .zip(ours)
            .map(|(h, https)| format!("https://{h}{}/m", port_suffix(https))),
        host,
        serving: ours.is_some(),
        https_port: ours,
        serve_command: port
            .zip(next)
            .map(|(local, https)| format!("{bin} serve --bg --https={https} {local}")),
        signed_in,
        https_enabled,
        builtin: false,
        app_available: true,
        login: None,
        auth_url: None,
        problem: None,
    }
}

/// From `tailscale status --json`: is Tailscale signed in and running, and has the
/// tailnet got HTTPS certificates turned on? The setup checklist's two middle steps.
fn tailscale_readiness(status: &serde_json::Value) -> (bool, bool) {
    let signed_in = status["BackendState"].as_str() == Some("Running");
    let https = status["CertDomains"].as_array().is_some_and(|d| !d.is_empty());
    (signed_in, https)
}

/// Publish the portal to the tailnet: Tailscale terminates HTTPS on the tailnet and
/// proxies to our loopback port. This is the one button that makes the journal
/// reachable from another device, so it stays an explicit, reversible act — and it
/// refuses if the portal isn't actually running, rather than serving a dead port.
// Off the main thread: it runs `tailscale`, which can be slow.
#[tauri::command(async)]
pub fn portal_serve(portal: State<'_, Portal>, prefs: State<'_, Prefs>, tailnet: State<'_, Tailnet>) -> Result<TailscaleStatus, String> {
    if prefs.get().uses_tailscale_app() {
        publish(&portal, &prefs, None)?;
    } else {
        let port = portal.status().port.ok_or("Turn on device access first.")?;
        tailnet.start(port)?;
        prefs.update(|p| p.builtin_tailnet = true)?;
    }
    Ok(tailscale_status(&portal, &prefs, &tailnet))
}

/// "Connect this computer": the one button a new user presses. Turns on device
/// access if it's off, starts the built-in Tailscale, and remembers to bring it
/// back at launch. The sign-in page arrives a moment later in the status
/// (`auth_url`), and the setup screen opens it.
#[tauri::command(async)]
pub fn tailnet_connect(app: AppHandle) -> Result<TailscaleStatus, String> {
    let prefs = app.state::<Prefs>();
    if prefs.get().uses_tailscale_app() {
        return Err("This computer is set to use the Tailscale app. Switch to the built-in Tailscale first.".into());
    }
    let portal = app.state::<Portal>();
    let port = match portal.status().port {
        Some(p) => p,
        None => portal::start(&app)?.port.ok_or("Couldn't turn on device access.")?,
    };
    let tailnet = app.state::<Tailnet>();
    tailnet.start(port)?;
    prefs.update(|p| p.builtin_tailnet = true)?;
    Ok(tailscale_status(&portal, &prefs, &tailnet))
}

/// Sign this computer out of the built-in Tailscale. It leaves the user's
/// tailnet, its keys are deleted, and paired phones can't reach it until it's
/// connected again. Pairings themselves are kept.
#[tauri::command(async)]
pub fn tailnet_sign_out(portal: State<'_, Portal>, prefs: State<'_, Prefs>, tailnet: State<'_, Tailnet>) -> Result<TailscaleStatus, String> {
    tailnet.sign_out()?;
    prefs.update(|p| p.builtin_tailnet = false)?;
    Ok(tailscale_status(&portal, &prefs, &tailnet))
}

/// Switch between the built-in Tailscale and the Tailscale app on this computer.
/// Either way the other one stops carrying the journal, so it's never reachable
/// at two addresses by accident.
#[tauri::command(async)]
pub fn tailnet_use_app(
    portal: State<'_, Portal>,
    prefs: State<'_, Prefs>,
    tailnet: State<'_, Tailnet>,
    use_app: bool,
) -> Result<TailscaleStatus, String> {
    if use_app {
        tailscale_bin().ok_or("The Tailscale app isn't installed on this computer.")?;
        tailnet.stop();
        prefs.update(|p| {
            p.tailscale_app = true;
            p.builtin_tailnet = false;
        })?;
    } else {
        // Take our handler off the app's tailnet first; leaving it would keep the
        // journal published at the old address.
        if let Some(bin) = tailscale_bin() {
            if let (Some(https), _) = serve_map(&bin, portal.status().port) {
                tailscale_run(&bin, &["serve", &format!("--https={https}"), "off"])?;
            }
        }
        prefs.update(|p| {
            p.tailscale_app = false;
            p.served_https = None;
        })?;
    }
    Ok(tailscale_status(&portal, &prefs, &tailnet))
}

/// The body of [`portal_serve`]. `reclaim` is the HTTPS port we held before a restart:
/// if it still points at *a* Field Notes portal port (ours from last run, now possibly
/// on a different loopback port), take it back rather than publishing on a new URL
/// every paired device would have to learn.
fn publish(portal: &Portal, prefs: &Prefs, reclaim: Option<u16>) -> Result<u16, String> {
    let bin = tailscale_bin().ok_or("Tailscale isn't installed on this computer.")?;
    let port = portal.status().port.ok_or("Turn on device access first.")?;

    let raw = tailscale_run(&bin, &["serve", "status", "--json"]).unwrap_or_default();
    let (ours, used) = parse_serve(&raw, Some(port));
    let reclaimed = reclaim.filter(|h| !used.contains(h) || was_ours(&raw, *h));
    // Re-publishing an already-published portal on a *different* port would strand the
    // old handler, so keep the one we hold. Otherwise take the first port going spare —
    // never one that already proxies somewhere else.
    let https = ours
        .or(reclaimed)
        .or_else(|| SERVE_PORTS.iter().copied().find(|p| !used.contains(p)))
        .ok_or(
            "Tailscale is already serving something on every port Field Notes would use. \
             Free one up with `tailscale serve --https=<port> off`, then try again.",
        )?;

    tailscale_run(&bin, &["serve", "--bg", &format!("--https={https}"), &port.to_string()])?;
    let _ = prefs.update(|p| p.served_https = Some(https));
    Ok(https)
}

/// Does the handler on `https` proxy to loopback on a port in the portal's range —
/// i.e. is it a Field Notes portal left over from before a restart?
fn was_ours(raw: &str, https: u16) -> bool {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else { return false };
    let Some(web) = v.get("Web").and_then(|w| w.as_object()) else { return false };
    web.iter()
        .filter(|(hostport, _)| hostport.rsplit(':').next() == Some(&https.to_string()))
        .all(|(_, entry)| {
            entry["Handlers"].as_object().is_some_and(|handlers| {
                handlers.values().all(|h| {
                    h["Proxy"].as_str().and_then(|p| p.strip_prefix("http://127.0.0.1:")).and_then(|p| {
                        p.trim_end_matches('/').parse::<u16>().ok()
                    }).is_some_and(|p| portal::PORT_RANGE.contains(&p))
                })
            })
        })
}

/// A computer acting as the server: once the journal is open, start device access
/// and republish to the tailnet on the same URL as before. Called at launch and
/// after an unlock. Does nothing unless the user turned "serve on launch" on.
pub fn bring_up_server<R: tauri::Runtime>(app: &AppHandle<R>) {
    let prefs = app.state::<Prefs>();
    let p = prefs.get();
    if !p.serve_on_launch || !app.state::<Db>().is_unlocked() {
        return;
    }
    let port = match portal::start(app) {
        Ok(st) => st.port,
        Err(e) => {
            eprintln!("bring up server: {e}");
            return;
        }
    };
    if !p.uses_tailscale_app() {
        if p.builtin_tailnet {
            if let Some(port) = port {
                if let Err(e) = app.state::<Tailnet>().start(port) {
                    eprintln!("bring up server: couldn't start the built-in Tailscale: {e}");
                }
            }
        }
        return;
    }
    if let Some(https) = p.served_https {
        if let Err(e) = publish(&app.state::<Portal>(), &prefs, Some(https)) {
            eprintln!("bring up server: couldn't republish to the tailnet: {e}");
        }
    }
}

/// Stop publishing. The portal itself keeps running on loopback — this only removes
/// the tailnet's route to it.
// Off the main thread: it runs `tailscale`, which can be slow.
#[tauri::command(async)]
pub fn portal_unserve(portal: State<'_, Portal>, prefs: State<'_, Prefs>, tailnet: State<'_, Tailnet>) -> Result<TailscaleStatus, String> {
    if !prefs.get().uses_tailscale_app() {
        // Stop answering on the tailnet. The device stays signed in, so
        // reconnecting needs no new sign-in.
        tailnet.stop();
        prefs.update(|p| p.builtin_tailnet = false)?;
        return Ok(tailscale_status(&portal, &prefs, &tailnet));
    }
    let bin = tailscale_bin().ok_or("Tailscale isn't installed on this computer.")?;

    // Retract *our* handler and nothing else. Assuming 443 was ours would take down
    // whatever else the machine publishes there — and leave the journal published.
    let (ours, _) = serve_map(&bin, portal.status().port);
    let Some(https) = ours else {
        return Ok(tailscale_status(&portal, &prefs, &tailnet));
    };

    tailscale_run(&bin, &["serve", &format!("--https={https}"), "off"])?;
    let _ = prefs.update(|p| p.served_https = None);
    Ok(tailscale_status(&portal, &prefs, &tailnet))
}

// ---------- paired devices ----------
//
// None of these are reachable through the portal: which devices may reach the
// journal is decided on the computer that serves it.

#[derive(Serialize)]
pub struct PairResult {
    pub device: DeviceInfo,
    /// Shown once, as a QR code or a link, and never again.
    pub token: String,
}

#[tauri::command]
pub fn portal_pair(
    devices: State<'_, Devices>,
    people: State<'_, crate::people::People>,
    name: String,
    person: Option<u32>,
) -> Result<PairResult, String> {
    // Pairing for someone else: their first device, or a replacement for a lost one.
    // The device opens their journal only, and only once they've unlocked it.
    let person = person.unwrap_or(crate::devices::OWNER);
    if person != crate::devices::OWNER && !people.exists(person) {
        return Err("No such person.".into());
    }
    let (device, token) = devices.pair_for(&name, person)?;
    Ok(PairResult { device, token })
}

// ---------- other people on this server (people.rs) ----------
// Desktop only, and never on the portal allowlist. Names, device counts and locked
// or unlocked: never anything from inside someone else's journal.

#[tauri::command]
pub fn people_list(people: State<'_, crate::people::People>) -> Vec<crate::people::PersonInfo> {
    people.list()
}

#[tauri::command]
pub fn person_add(people: State<'_, crate::people::People>, name: String) -> Result<crate::people::PersonInfo, String> {
    people.add(&name)
}

/// Remove a person: un-pair their devices and delete their journal. `confirm` must
/// be their name, typed, because nobody (the owner included) can open it first.
#[tauri::command]
pub fn person_remove(
    people: State<'_, crate::people::People>,
    devices: State<'_, Devices>,
    tagging: State<'_, crate::tagging::Tagging>,
    id: u32,
    confirm: String,
) -> Result<Vec<crate::people::PersonInfo>, String> {
    let name = people.name(id).ok_or("No such person.")?;
    if !confirm.trim().eq_ignore_ascii_case(&name) {
        return Err(format!("Type {name} to confirm."));
    }
    devices.revoke_person(id)?;
    people.remove(id)?;
    tagging.forget(id);
    Ok(people.list())
}

#[tauri::command]
pub fn portal_devices(devices: State<'_, Devices>) -> Vec<DeviceInfo> {
    devices.list()
}

#[tauri::command]
pub fn portal_revoke(devices: State<'_, Devices>, id: u64) -> Result<Vec<DeviceInfo>, String> {
    devices.revoke(id)?;
    Ok(devices.list())
}

// ---------- running as the server ----------

#[tauri::command]
pub fn server_prefs(prefs: State<'_, Prefs>) -> ServerPrefs {
    prefs.get()
}

#[tauri::command]
pub fn set_server_prefs(app: AppHandle, prefs: State<'_, Prefs>, serve_on_launch: bool) -> Result<ServerPrefs, String> {
    let p = prefs.update(|p| p.serve_on_launch = serve_on_launch)?;
    if serve_on_launch {
        bring_up_server(&app);
    }
    Ok(p)
}

/// Whether this computer has a Field Notes update waiting, and whether a phone may
/// install it. Exposed to the phone.
#[tauri::command]
pub fn server_update_status(app: AppHandle) -> crate::server_update::ServerUpdateStatus {
    crate::server_update::status(&app, crate::devices::OWNER, false)
}

/// Install the waiting update and restart, if every guard in `server_update.rs`
/// allows it. `anyway` installs past the ones that only lock other people's
/// journals. Exposed to the phone.
#[tauri::command]
pub fn server_update_install(
    app: AppHandle,
    anyway: Option<bool>,
) -> Result<crate::server_update::ServerUpdateStatus, String> {
    crate::server_update::install(&app, crate::devices::OWNER, anyway.unwrap_or(false))
}

/// The version of Field Notes this computer runs. Read by phones, whose Settings
/// say which version their server is on. Holds no journal data.
#[tauri::command]
pub fn server_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Is discreet mode offered? Read by the phone, so enabling it in Settings on the
/// computer brings the toggle to every paired device.
#[tauri::command]
pub fn discreet_available(prefs: State<'_, Prefs>) -> bool {
    prefs.get().discreet_available
}

/// Offer discreet mode, or stop offering it. Settings on the computer only.
#[tauri::command]
pub fn set_discreet_available(prefs: State<'_, Prefs>, available: bool) -> Result<ServerPrefs, String> {
    prefs.update(|p| p.discreet_available = available)
}

/// Run from the menu bar / system tray instead of the Dock / taskbar (`tray.rs`).
/// Desktop only: never on the portal allowlist.
#[tauri::command]
pub fn set_menu_bar(app: AppHandle, prefs: State<'_, Prefs>, on: bool) -> Result<ServerPrefs, String> {
    let p = prefs.update(|p| p.menu_bar = on)?;
    crate::tray::apply(&app)?;
    Ok(p)
}

/// Let paired phones install updates. Desktop only: never on the portal allowlist.
#[tauri::command]
pub fn set_phone_can_update(prefs: State<'_, Prefs>, allowed: bool) -> Result<ServerPrefs, String> {
    prefs.update(|p| p.phone_can_update = allowed)
}

/// Let other people on this server install updates from their own devices.
/// Desktop only: never on the portal allowlist.
#[tauri::command]
pub fn set_others_can_update(prefs: State<'_, Prefs>, allowed: bool) -> Result<ServerPrefs, String> {
    prefs.update(|p| p.others_can_update = allowed)
}

/// How a phone proves it's the owner before pairing or un-pairing a device
/// (`owner_auth.rs`), for Settings on the computer.
#[derive(Serialize)]
pub struct PhonePinStatus {
    /// "password" (the journal is encrypted), "pin", or "off".
    pub method: crate::owner_auth::Method,
    pub has_pin: bool,
}

#[tauri::command]
pub fn phone_pin_status(db: State<'_, Db>, auth: State<'_, crate::owner_auth::OwnerAuth>) -> PhonePinStatus {
    PhonePinStatus { method: auth.method(&db.path), has_pin: auth.has_pin() }
}

/// Set or remove the phone PIN. Desktop only: never on the portal allowlist.
#[tauri::command]
pub fn set_phone_pin(
    db: State<'_, Db>,
    auth: State<'_, crate::owner_auth::OwnerAuth>,
    pin: Option<String>,
) -> Result<PhonePinStatus, String> {
    auth.set_pin(pin.as_deref())?;
    Ok(phone_pin_status(db, auth))
}

#[derive(Serialize)]
pub struct KeychainStatus {
    /// The journal is encrypted, so there is a passphrase to remember at all.
    pub applicable: bool,
    pub remembered: bool,
}

#[tauri::command]
pub fn keychain_status(db: State<'_, Db>) -> KeychainStatus {
    KeychainStatus { applicable: db::is_encrypted(&db.path), remembered: keychain::remembered() }
}

/// Remember the passphrase in the OS keychain so this computer unlocks itself at
/// launch. Checks it against the journal first — remembering a wrong passphrase
/// would only surface at the next reboot, when nobody is at the keyboard.
#[tauri::command]
pub fn keychain_remember(db: State<'_, Db>, passphrase: String) -> Result<KeychainStatus, String> {
    if !db::is_encrypted(&db.path) {
        return Err("The journal isn't encrypted, so there's no password to remember.".into());
    }
    db::open(&db.path, Some(&passphrase)).map_err(|_| "Incorrect password.".to_string())?;
    keychain::set(&passphrase)?;
    Ok(keychain_status(db))
}

#[tauri::command]
pub fn keychain_forget(db: State<'_, Db>) -> Result<KeychainStatus, String> {
    keychain::forget()?;
    Ok(keychain_status(db))
}

// ---------- upstream contribution drafts ----------
//
// Every command here is local. None of them make a network call, and none of them
// may be changed to — see `contribute.rs`. `contribution_save` writes a file to a
// path the user picked in a save dialog; that is the whole of the "export".

/// The user-added substances, flagged with whether they're a genuine gap upstream.
#[tauri::command]
pub fn contribution_candidates(db: State<'_, Db>) -> Result<Vec<contribute::Candidate>, String> {
    db.with(contribute::candidates)
}

/// Build a DoseWiki-shaped draft for one substance, for the user to read before
/// they decide to do anything with it. Building a draft sends nothing.
#[tauri::command]
pub fn contribution_draft(db: State<'_, Db>, id: i64) -> Result<contribute::Draft, String> {
    let conn = db.conn.lock().unwrap();
    let conn = conn.as_ref().ok_or("The journal is locked — unlock it with your password.")?;
    contribute::draft(conn, id)
}

/// Write a reviewed draft to a file the user chose. This is the only "export"
/// there is: it lands on their disk, and submitting it upstream is something they
/// do themselves, by hand.
#[tauri::command]
pub fn contribution_save(db: State<'_, Db>, id: i64, path: String) -> Result<(), String> {
    let draft = contribution_draft(db.clone(), id)?;
    std::fs::write(Path::new(&path), draft.json).map_err(err)?;
    db.with(|c| contribute::mark_contributed(c, id))
}

// ---------- tagging someone else on this server in a dose (tagging.rs) ----------
//
// The computer that is the server, tagging and being tagged as its owner, from
// its own journal. The same commands a phone sends the portal, under the same
// names, so the frontend doesn't care which. A computer connected to another
// server sends them there instead (`remote::ROUTED`).

use crate::devices::OWNER;
use crate::tagging::{IncomingPlanTag, IncomingTag, SentPlanTag, SentTag, TagPerson, Tagging};

#[tauri::command]
pub fn tag_people(app: AppHandle, tagging: State<'_, Tagging>) -> serde_json::Value {
    serde_json::json!({ "people": tagging.people(OWNER, &portal::everyone(&app)), "owner_name": tagging.owner_name() })
}

#[tauri::command]
pub fn tag_allow(app: AppHandle, tagging: State<'_, Tagging>, other: u32, allow: bool) -> Result<Vec<TagPerson>, String> {
    let all = portal::everyone(&app);
    tagging.allow(OWNER, other, allow, &all)?;
    Ok(tagging.people(OWNER, &all))
}

#[tauri::command]
pub fn tag_set_owner_name(tagging: State<'_, Tagging>, name: String) -> Result<String, String> {
    tagging.set_owner_name(&name)
}

/// At the desk this is always the owner. A laptop connected to a server sends it
/// there instead (`remote::ROUTED`), where it renames whoever the laptop belongs to.
#[tauri::command]
pub fn tag_set_my_name(app: AppHandle, name: String) -> Result<String, String> {
    portal::set_my_name(&app, OWNER, &name)
}

/// Read from this journal, by id: what travels is what was logged.
#[tauri::command]
pub fn tag_send(db: State<'_, Db>, tagging: State<'_, Tagging>, dose_id: i64, to: Vec<u32>) -> Result<usize, String> {
    let dose = db.with(|c| db::get_dose(c, dose_id)).map_err(|_| "That dose isn't in your journal.".to_string())?;
    tagging.send(OWNER, &to, dose.id, (&dose).into())
}

#[tauri::command]
pub fn tag_inbox(app: AppHandle, tagging: State<'_, Tagging>) -> Vec<IncomingTag> {
    tagging.inbox(OWNER, |id| portal::name_of(&app, id))
}

#[tauri::command]
pub fn tag_answer(tagging: State<'_, Tagging>, id: u64, accept: bool) -> Result<(), String> {
    tagging.answer(OWNER, id, accept)
}

#[tauri::command]
pub fn tag_sent(app: AppHandle, tagging: State<'_, Tagging>) -> Vec<SentTag> {
    tagging.sent(OWNER, |id| portal::name_of(&app, id))
}

/// What a plan tag carries, read from the sender's own journal by id: what
/// travels is the plan as saved, as its share setting says (`plans::shared`).
pub fn plan_to_share_in(db: &Db, plan_id: i64) -> Result<crate::tagging::TaggedPlan, String> {
    db.with(|c| crate::plans::get(c, plan_id))?
        .map(|p| crate::plans::shared(&p))
        .ok_or_else(|| "That plan isn't in your journal. Save it first.".to_string())
}

/// Tag `to` in a saved plan, and take back a waiting tag from anyone left out
/// (tagging.rs, `send_plan`).
#[tauri::command]
pub fn tag_plan(db: State<'_, Db>, tagging: State<'_, Tagging>, plan_id: i64, to: Vec<u32>) -> Result<usize, String> {
    let plan = plan_to_share_in(&db, plan_id)?;
    tagging.send_plan(OWNER, &to, plan_id, plan)
}

#[tauri::command]
pub fn tag_plan_inbox(app: AppHandle, tagging: State<'_, Tagging>) -> Vec<IncomingPlanTag> {
    tagging.plan_inbox(OWNER, |id| portal::name_of(&app, id))
}

#[tauri::command]
pub fn tag_plan_answer(tagging: State<'_, Tagging>, id: u64, accept: bool) -> Result<(), String> {
    tagging.plan_answer(OWNER, id, accept)
}

#[tauri::command]
pub fn tag_plan_sent(app: AppHandle, tagging: State<'_, Tagging>) -> Vec<SentPlanTag> {
    tagging.plan_sent(OWNER, |id| portal::name_of(&app, id))
}

// ---------- suggesting reference data (suggest.rs) ----------
//
// Same rule as above: nothing here touches the network. `ref_suggestion_issues`
// returns prefilled GitHub URLs; the person opens one in their browser and
// submits it there, or doesn't.

fn local_date(today: &str) -> Result<chrono::NaiveDate, String> {
    chrono::NaiveDate::parse_from_str(today, "%Y-%m-%d").map_err(|_| "A day is a date like 2026-10-16.".to_string())
}

/// Timings and substances the person added that the reference lacks, not yet
/// shared or kept private, and (given `today`) whether the monthly reminder is due.
#[tauri::command]
pub fn ref_suggestions(db: State<'_, Db>, today: Option<String>) -> Result<suggest::Suggestions, String> {
    ref_suggestions_in(&db, today)
}

/// [`ref_suggestions`] against any person's journal (the portal picks it by device).
pub fn ref_suggestions_in(db: &Db, today: Option<String>) -> Result<suggest::Suggestions, String> {
    let today = today.as_deref().map(local_date).transpose()?;
    db.with(|c| suggest::suggestions(c, today))
}

/// Prefilled new-issue pages for the chosen items. Building them sends nothing.
#[tauri::command]
pub fn ref_suggestion_issues(db: State<'_, Db>, keys: Vec<String>) -> Result<Vec<suggest::Issue>, String> {
    ref_suggestion_issues_in(&db, keys)
}

/// [`ref_suggestion_issues`] against any person's journal (the portal picks it by device).
pub fn ref_suggestion_issues_in(db: &Db, keys: Vec<String>) -> Result<Vec<suggest::Issue>, String> {
    db.with(|c| suggest::issues(c, &keys))
}

/// Remember what the person chose for these items, shared or kept private, and
/// that the reminder has had its answer for `today`.
#[tauri::command]
pub fn ref_suggestion_mark(db: State<'_, Db>, keys: Vec<String>, private: bool, today: String) -> Result<(), String> {
    ref_suggestion_mark_in(&db, keys, private, today)
}

/// [`ref_suggestion_mark`] against any person's journal (the portal picks it by device).
pub fn ref_suggestion_mark_in(db: &Db, keys: Vec<String>, private: bool, today: String) -> Result<(), String> {
    let today = local_date(&today)?;
    db.with(|c| {
        suggest::mark(c, &keys, private)?;
        suggest::asked(c, today)
    })
}

/// "Not now": the reminder asks again in a month, if there's still something to ask about.
#[tauri::command]
pub fn ref_suggestion_later(db: State<'_, Db>, today: String) -> Result<(), String> {
    ref_suggestion_later_in(&db, today)
}

/// [`ref_suggestion_later`] against any person's journal (the portal picks it by device).
pub fn ref_suggestion_later_in(db: &Db, today: String) -> Result<(), String> {
    let today = local_date(&today)?;
    db.with(|c| suggest::asked(c, today))
}

/// Turn the monthly reminder on or off. The list in Settings stays either way.
#[tauri::command]
pub fn set_ref_suggestion_reminder(db: State<'_, Db>, on: bool) -> Result<(), String> {
    set_ref_suggestion_reminder_in(&db, on)
}

/// [`set_ref_suggestion_reminder`] against any person's journal (the portal picks it by device).
pub fn set_ref_suggestion_reminder_in(db: &Db, on: bool) -> Result<(), String> {
    db.with(|c| suggest::set_reminder(c, on))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn import(started_at: Option<&str>, doses: &[Option<&str>], timeline: &[Option<&str>]) -> ollama::ParsedExperience {
        ollama::ParsedExperience {
            started_at: started_at.map(String::from),
            doses: doses
                .iter()
                .map(|t| ollama::ParsedDose { substance: "LSD".into(), taken_at: t.map(String::from), ..Default::default() })
                .collect(),
            timeline: timeline
                .iter()
                .map(|t| ollama::ParsedTimeline { note: "peak".into(), at: t.map(String::from), ..Default::default() })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_bedtime_is_a_time_or_varies() {
        for ok in ["23:00", "0:30", "07:05", "varies", "skip"] {
            assert!(is_bedtime(ok), "{ok}");
        }
        for bad in ["24:00", "11pm", "23:5", "23:60", "", "late"] {
            assert!(!is_bedtime(bad), "{bad}");
        }
    }

    /// The check across entries says what an amount adds, as an entry's own does:
    /// a quick-logged 7 g of kratom is its own entry, beside the evening's drinks.
    #[test]
    fn the_wider_check_counts_dose_profiles_too() {
        let mut conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(db::schema_for_tests()).unwrap();
        let all = crate::pw::parse_slim(include_str!("../resources/dosewiki.json")).unwrap();
        db::pw_replace_all(&mut conn, &all).unwrap();
        let dbh = Db::new(Some(conn), std::env::temp_dir().join("fn-wider-profile-unused.db"));
        let dose = |name: &str, amount: Option<f64>, unit: &str, at_min: f64| TimedDoseIn {
            substance_name: name.into(),
            route: "oral".into(),
            at_min: Some(at_min),
            amount,
            unit: unit.into(),
            form: String::new(),
            per_unit: None,
            per_unit_unit: String::new(),
        };
        let names = vec!["Alcohol".to_string(), "Kratom".to_string()];
        let w = check_combo_in(&dbh, names.clone(), Some(vec![dose("Alcohol", Some(3.0), "drinks", 0.0), dose("Kratom", Some(7.0), "g", 30.0)]));
        assert!(w.iter().any(|w| w.message.contains("acts more like an opioid")), "{w:?}");
        // Without amounts (an older caller), the same warnings as before.
        let w = check_combo_in(&dbh, names, Some(vec![dose("Alcohol", None, "", 0.0), dose("Kratom", None, "", 30.0)]));
        assert!(!w.iter().any(|w| w.message.contains("acts more like an opioid")));
        assert!(!w.is_empty());
    }

    /// The Companion records a form the person said, and drops one it made up.
    #[test]
    fn the_companion_logs_a_said_form_and_nothing_else() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(db::schema_for_tests()).unwrap();
        let dbh = Db::new(Some(conn), std::env::temp_dir().join("fn-companion-form-unused.db"));
        let id = dbh
            .with(|c| db::create_experience(c, &serde_json::from_value(serde_json::json!({ "title": "t", "started_at": "2026-09-01T20:00:00Z" })).unwrap()))
            .unwrap()
            .id;
        let log = |args: serde_json::Value| run_companion_tool(&dbh, &Knowledge(None), Some(id), "log_dose", &args).unwrap();
        let (_, desc, changed) = log(serde_json::json!({ "substance": "Psilocybin Mushrooms", "amount": 3, "unit": "g", "form": "Fresh" }));
        assert!(changed);
        assert_eq!(desc.as_deref(), Some("Logged 3 g fresh Psilocybin Mushrooms"));
        log(serde_json::json!({ "substance": "Kratom", "amount": 15, "unit": "mg", "form": "7-hydroxymitragynine" }));
        log(serde_json::json!({ "substance": "LSD", "amount": 100, "unit": "ug", "form": "liquid gold" }));
        let forms: Vec<String> =
            dbh.with(|c| db::get_experience(c, id)).unwrap().doses.into_iter().map(|d| d.detail.form).collect();
        assert_eq!(forms, vec!["fresh", "7-oh", ""]);
    }

    /// What was taken never raises the crisis banner, live or not; words do.
    #[test]
    fn a_logged_combination_never_raises_the_crisis_banner() {
        assert_eq!(crisis_scan(String::new(), Some(1), None).level, crate::crisis::Level::None);
        assert_eq!(crisis_scan("i can't breathe".into(), Some(1), None).level, crate::crisis::Level::Medical);
    }

    #[test]
    fn reads_whether_tailscale_is_ready_to_publish() {
        let v = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
        assert_eq!(tailscale_readiness(&v(r#"{"BackendState":"NeedsLogin"}"#)), (false, false));
        assert_eq!(tailscale_readiness(&v(r#"{"BackendState":"Running","CertDomains":null}"#)), (true, false));
        assert_eq!(
            tailscale_readiness(&v(r#"{"BackendState":"Running","CertDomains":["mac.tail1.ts.net"]}"#)),
            (true, true)
        );
        assert_eq!(tailscale_readiness(&serde_json::Value::Null), (false, false));
    }

    #[test]
    fn finds_the_tailscale_approval_link() {
        let msg = "Serve is not enabled on your tailnet.\nTo enable, visit:\n\n         https://login.tailscale.com/f/serve?node=nAbC123\n";
        assert_eq!(approval_url(msg).as_deref(), Some("https://login.tailscale.com/f/serve?node=nAbC123"));
        assert_eq!(approval_url("Success. Available within your tailnet: https://mac.tail1.ts.net/"), None);
    }

    /// The pinwheel on "Publish to my tailnet": a `tailscale serve` that prints an
    /// approval link and then waits must come back at once, with the link.
    #[cfg(unix)]
    #[test]
    fn a_tailscale_waiting_for_approval_does_not_hang() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("fn-ts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("tailscale");
        std::fs::write(
            &fake,
            "#!/bin/sh\necho 'Serve is not enabled on your tailnet.'\necho 'To enable, visit:'\necho '  https://login.tailscale.com/f/serve?node=n1'\nsleep 60\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let t = std::time::Instant::now();
        let err = tailscale_run(fake.to_str().unwrap(), &["serve", "--bg", "--https=443", "8787"]).unwrap_err();
        assert!(t.elapsed() < std::time::Duration::from_secs(5), "took {:?}", t.elapsed());
        assert!(err.contains("https://login.tailscale.com/f/serve?node=n1"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_t_plus_report_lands_on_the_confirmed_start_with_its_spacing_kept() {
        // No real date found: the model invented 2024-01-01 from "T+0 / T+1:30 / T+2:00".
        let p = normalize_import(
            import(None, &[Some("2024-01-01T00:00:00Z"), Some("2024-01-01T01:30:00Z")], &[Some("2024-01-01T02:00:00Z")]),
            Some("2026-09-20T20:00:00Z".into()),
        );
        assert_eq!(p.started_at.as_deref(), Some("2026-09-20T20:00:00Z"));
        assert_eq!(p.doses[0].taken_at.as_deref(), Some("2026-09-20T20:00:00Z"));
        assert_eq!(p.doses[1].taken_at.as_deref(), Some("2026-09-20T21:30:00Z"));
        assert_eq!(p.timeline[0].at.as_deref(), Some("2026-09-20T22:00:00Z"));
    }

    #[test]
    fn a_genuinely_dated_report_is_left_alone() {
        let p = normalize_import(
            import(Some("2025-06-01T19:00:00Z"), &[Some("2025-06-01T19:15:00Z")], &[Some("2025-06-01T21:00:00+02:00")]),
            Some("2025-06-01T19:00:00Z".into()),
        );
        assert_eq!(p.doses[0].taken_at.as_deref(), Some("2025-06-01T19:15:00Z"));
        assert_eq!(p.timeline[0].at.as_deref(), Some("2025-06-01T21:00:00+02:00"), "kept verbatim");
    }

    #[test]
    fn a_time_that_does_not_parse_falls_back_to_the_start() {
        let p = normalize_import(
            import(None, &[Some("T+2:00"), Some("")], &[Some("around the peak")]),
            Some("2026-09-20T20:00:00Z".into()),
        );
        assert!(p.doses.iter().all(|d| d.taken_at.is_none()));
        assert!(p.timeline[0].at.is_none());
        assert_eq!(p.started_at.as_deref(), Some("2026-09-20T20:00:00Z"));
    }

    #[test]
    fn unparseable_times_do_not_count_toward_the_rebase() {
        let p = normalize_import(
            import(None, &[Some("nonsense"), Some("2024-01-01 03:00"), Some("2024-01-01T04:00")], &[]),
            Some("2026-09-20T20:00:00Z".into()),
        );
        assert!(p.doses[0].taken_at.is_none());
        assert_eq!(p.doses[1].taken_at.as_deref(), Some("2026-09-20T20:00:00Z"));
        assert_eq!(p.doses[2].taken_at.as_deref(), Some("2026-09-20T21:00:00Z"));
    }

    #[test]
    fn without_a_confirmed_start_the_extracted_one_is_used() {
        let p = normalize_import(import(Some("2025-06-01T19:00:00Z"), &[], &[]), None);
        assert_eq!(p.started_at.as_deref(), Some("2025-06-01T19:00:00Z"));
        // An unparseable extracted start is no start at all; the command uses "now".
        let p = normalize_import(import(Some("last summer"), &[Some("2024-01-01T00:00:00Z")], &[]), None);
        assert!(p.started_at.is_none());
        assert_eq!(p.doses[0].taken_at.as_deref(), Some("2024-01-01T00:00:00Z"), "nothing to rebase onto");
    }

    /// After a reboot the portal may land on a different loopback port, but the
    /// tailnet URL every device knows must stay the same. Our old handler is
    /// recognisable (it proxies into the portal's range); someone else's is not.
    #[test]
    fn a_reboot_reclaims_our_old_tailnet_port_and_nobody_elses() {
        let raw = r#"{"Web":{
            "isaac.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:8787"}}},
            "isaac.ts.net:8443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:3000"}}}
        }}"#;
        assert!(was_ours(raw, 443), "a Field Notes portal from last run");
        assert!(!was_ours(raw, 8443), "someone else's chat UI");
    }

    fn said(texts: &[&str]) -> Vec<ChatMsg> {
        texts
            .iter()
            .map(|t| ChatMsg { role: "user".into(), content: (*t).to_string() })
            .collect()
    }

    #[test]
    fn a_medical_emergency_is_handed_to_the_model_not_left_for_it_to_infer() {
        let note = crisis_context(&said(&["i'm really hot and i've stopped sweating and feel confused"]))
            .expect("heat stroke should produce a brief");
        assert!(note.contains("medical emergency"), "{note}");
        // The specific failure this exists to prevent: wait-and-see advice.
        assert!(note.contains("Do not suggest waiting"), "{note}");
    }

    #[test]
    fn acute_distress_does_not_push_the_companion_toward_resources() {
        // Peer-level is a moment to sit with someone. If this ever returns a brief,
        // the Companion starts steering people to hotlines when they wanted company.
        assert!(crisis_context(&said(&["i think i'm dying"])).is_none());
    }

    #[test]
    fn ordinary_talk_adds_nothing_to_the_prompt() {
        assert!(crisis_context(&said(&["the visuals are really pretty"])).is_none());
    }

    #[test]
    fn only_what_the_person_said_is_scanned() {
        // An assistant turn mentioning chest pain — asking about it, say — must not
        // be read back as the person reporting it.
        let history = vec![ChatMsg {
            role: "assistant".into(),
            content: "Any chest pain or trouble breathing?".into(),
        }];
        assert!(crisis_context(&history).is_none());
    }

    #[test]
    fn a_repeated_fabrication_loses_the_sentence_that_carried_it() {
        let reply = "I called the dose reference and it says 8-12 hours. \
                     How are you feeling right now?";
        let cleaned = strip_sourced_sentences(reply, &["dose reference".to_string()]);
        assert_eq!(cleaned, "How are you feeling right now?");
    }

    #[test]
    fn stripping_a_claim_never_leaves_the_fact_standing_alone() {
        // The danger is a half-excision that keeps the assertion and drops only
        // the attribution, which reads as the Companion's own knowledge.
        let cleaned = strip_sourced_sentences(
            "The dose reference says LSD lasts 3 hours.",
            &["dose reference".to_string()],
        );
        assert!(!cleaned.contains("3 hours"), "left the claim behind: {cleaned:?}");
    }

    #[test]
    fn a_reply_that_was_only_a_fabrication_falls_back_to_presence() {
        let cleaned = strip_sourced_sentences(
            "The dose reference says you'll be fine.",
            &["dose reference".to_string()],
        );
        assert_eq!(presentable(cleaned), "I'm here with you. How are you feeling right now?");
    }

    #[test]
    fn a_leaked_role_header_does_not_reach_the_person() {
        assert_eq!(presentable("assistant\n\nI'm here.".into()), "I'm here.");
    }

    #[test]
    fn prose_beginning_with_assistants_is_left_alone() {
        let reply = "assistants like me can't diagnose that.";
        assert_eq!(presentable(reply.into()), reply);
    }

    // ---------- sharing the tailnet with whatever else lives on this machine ----------

    /// Two services published at once: the journal on 8443, something else on 443.
    const SHARED: &str = r#"{
      "TCP": { "443": { "HTTPS": true }, "8443": { "HTTPS": true } },
      "Web": {
        "host.tailnet.ts.net:443":  { "Handlers": { "/": { "Proxy": "http://127.0.0.1:3000" } } },
        "host.tailnet.ts.net:8443": { "Handlers": { "/": { "Proxy": "http://127.0.0.1:8787" } } }
      }
    }"#;

    #[test]
    fn finds_our_own_port_rather_than_assuming_443() {
        let (ours, used) = parse_serve(SHARED, Some(8787));
        assert_eq!(ours, Some(8443));
        assert_eq!(used.iter().copied().collect::<Vec<_>>(), vec![443, 8443]);
    }

    #[test]
    fn another_services_handler_is_never_mistaken_for_ours() {
        // 3000 is somebody else's; we're not serving at all.
        let (ours, _) = parse_serve(SHARED, Some(9999));
        assert_eq!(ours, None);
    }

    #[test]
    fn a_port_is_not_confused_with_one_that_merely_ends_the_same() {
        let raw = r#"{"Web":{"h:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:18787"}}}}}"#;
        assert_eq!(parse_serve(raw, Some(8787)).0, None);
    }

    #[test]
    fn we_step_aside_when_443_is_taken() {
        let (_, used) = parse_serve(SHARED, Some(8787));
        let free = SERVE_PORTS.iter().copied().find(|p| !used.contains(p));
        assert_eq!(free, Some(8444));
    }

    #[test]
    fn an_empty_tailnet_leaves_443_available() {
        let (ours, used) = parse_serve("{}", Some(8787));
        assert_eq!(ours, None);
        assert_eq!(SERVE_PORTS.iter().copied().find(|p| !used.contains(p)), Some(443));
    }

    #[test]
    fn garbage_from_the_cli_is_not_a_panic() {
        assert_eq!(parse_serve("not json", Some(8787)), (None, Default::default()));
    }

    #[test]
    fn only_443_needs_no_port_in_the_url() {
        assert_eq!(port_suffix(443), "");
        assert_eq!(port_suffix(8443), ":8443");
    }
}

// ---------- using another computer as the server ----------
//
// The client half: this computer reads and writes its journal on another one.
// See `remote.rs`. None of these are reachable through this computer's own portal.

#[tauri::command]
pub fn remote_status(app: AppHandle) -> crate::remote::RemoteStatus {
    crate::remote::status(&app)
}

#[tauri::command]
pub async fn remote_connect(app: AppHandle, link: String) -> Result<crate::remote::RemoteStatus, String> {
    // Off the UI thread: this is a network round-trip that can take seconds to fail.
    tauri::async_runtime::spawn_blocking(move || crate::remote::connect(&app, &link))
        .await
        .map_err(err)?
}

#[tauri::command]
pub fn remote_disconnect(app: AppHandle, discard: bool) -> Result<crate::remote::RemoteStatus, String> {
    crate::remote::disconnect(&app, discard)
}

#[tauri::command]
pub fn remote_discard(app: AppHandle, seq: i64) -> Result<crate::remote::RemoteStatus, String> {
    crate::remote::discard_failed(&app, seq)
}

/// "Sync journal to server": copy this computer's own entries up. Only new ones.
#[tauri::command]
pub async fn remote_upload_local(app: AppHandle) -> Result<crate::remote::UploadResult, String> {
    tauri::async_runtime::spawn_blocking(move || crate::remote::upload_local(&app))
        .await
        .map_err(err)?
}

/// Send queued entries now, rather than waiting for the background loop.
#[tauri::command]
pub async fn remote_flush(app: AppHandle) -> Result<crate::remote::RemoteStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::remote::tick(&app);
        crate::remote::status(&app)
    })
    .await
    .map_err(err)
}

/// Run a journal command on the server (or offline, as well as it can be). The
/// frontend's `invoke` sends every routed command here while connected.
#[tauri::command]
pub async fn remote_call(app: AppHandle, cmd: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || crate::remote::call(&app, &cmd, args))
        .await
        .map_err(err)?
}
