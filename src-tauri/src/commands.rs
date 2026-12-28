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
use crate::portal::{self, Portal};
use crate::pw::{self, PwInfo};
use crate::{Db, Knowledge};
use crate::stats;
use crate::suggest;
use serde::Serialize;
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
pub fn delete_experience(app: AppHandle, db: State<'_, Db>, id: i64) -> Result<(), String> {
    delete_experience_in(&db, id)?;
    // Shared or handed over and not yet answered: the entry is gone, so is the offer.
    if let Some(s) = app.try_state::<crate::sharing::Sharing>() {
        s.withdraw_experience(crate::devices::OWNER, id);
    }
    Ok(())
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

// ---------- emergency resources ----------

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
    crate::hide_console(&mut cmd);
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
    sharing: State<'_, crate::sharing::Sharing>,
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
    sharing.forget(id);
    Ok(people.list())
}

/// Someone forgot their password and has no recovery code: set their locked journal
/// aside so they can start a new one (people.rs, rule 8). `confirm` is their name,
/// typed. Returns the folder the old journal is in now.
#[tauri::command]
pub fn person_start_over(people: State<'_, crate::people::People>, id: u32, confirm: String) -> Result<String, String> {
    let name = people.name(id).ok_or("No such person.")?;
    if !confirm.trim().eq_ignore_ascii_case(&name) {
        return Err(format!("Type {name} to confirm."));
    }
    Ok(people.start_over(id)?.to_string_lossy().into_owned())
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

/// Say this server hosts a community (people.rs, rule 7): nobody else's password is
/// kept here, and every journal locks when unused. Desktop only: never on the
/// portal allowlist.
#[tauri::command]
pub fn set_community_hosting(
    prefs: State<'_, Prefs>,
    people: State<'_, crate::people::People>,
    on: bool,
) -> Result<ServerPrefs, String> {
    people.set_community(on)?;
    prefs.update(|p| p.community_hosting = on)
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

// ---------- sharing a trip report, and a sitter's handoff (sharing.rs) ----------
//
// The `_in` functions take whose journal and who's asking, so the computer that
// is the server (as its owner) and the portal (as the device's person) run the
// same code. A computer connected to another server sends these there instead
// (`remote::ROUTED`). Each reads or writes the caller's own journal and nothing else.

use crate::sharing::{self, Kind, Picks, SharePerson, SharedReport, SharedReportRow, SentRow, Sharing};

fn sharing_state<R: tauri::Runtime>(app: &AppHandle<R>) -> Result<State<'_, Sharing>, String> {
    app.try_state::<Sharing>().ok_or_else(|| "Sharing isn't available on this server.".to_string())
}

/// What `kind` would send of entry `experience_id`, built from this journal: the
/// preview, and exactly what `share_send_in` sends.
pub fn share_build_in(db: &Db, experience_id: i64, kind: Kind, picks: &Picks) -> Result<SharedReport, String> {
    let e = db
        .with(|c| db::get_experience(c, experience_id))
        .map_err(|_| "That entry isn't in your journal.".to_string())?;
    sharing::build(&e, kind, picks)
}

/// Offer entry `experience_id` to `to`, and note it in the sender's journal.
#[allow(clippy::too_many_arguments)]
pub fn share_send_in<R: tauri::Runtime>(
    app: &AppHandle<R>,
    person: u32,
    db: &Db,
    experience_id: i64,
    to: u32,
    kind: Kind,
    picks: &Picks,
    expires_days: Option<u32>,
) -> Result<u64, String> {
    let report = share_build_in(db, experience_id, kind, picks)?;
    let to_name = portal::name_of(app, to).ok_or("That person isn't on this server.")?;
    let s = sharing_state(app)?;
    let id = s.send(person, to, kind, experience_id, report, expires_days)?;
    let now = sharing::stamp(chrono::Utc::now());
    let days = if kind == Kind::Report { expires_days } else { None };
    if let Err(e) = db.with(|c| sharing::record_sent(c, id, kind, experience_id, to, &to_name, days, &now)) {
        let _ = s.withdraw(person, id);
        return Err(e);
    }
    Ok(id)
}

pub fn share_sent_in<R: tauri::Runtime>(app: &AppHandle<R>, person: u32, db: &Db, experience_id: Option<i64>) -> Result<Vec<SentRow>, String> {
    let s = sharing_state(app)?;
    db.with(|c| sharing::sent_rows(c, experience_id, |id| s.status(person, id)))
}

/// Take back one I sent that hasn't been answered, and forget it.
pub fn share_withdraw_in<R: tauri::Runtime>(app: &AppHandle<R>, person: u32, db: &Db, id: u64) -> Result<(), String> {
    if !db.with(|c| sharing::sent_exists(c, id))? {
        return Err("That isn't one you sent.".into());
    }
    sharing_state(app)?.withdraw(person, id)?;
    db.with(|c| sharing::forget_sent(c, id))
}

/// Accept (saved into the caller's own journal) or decline something offered.
/// A handoff keeps what `keep` ticks, all of it by default, under `title`.
pub fn share_answer_in<R: tauri::Runtime>(
    app: &AppHandle<R>,
    person: u32,
    db: &Db,
    id: u64,
    accept: bool,
    keep: Option<Picks>,
    title: Option<String>,
) -> Result<serde_json::Value, String> {
    let s = sharing_state(app)?;
    if !accept {
        s.decline(person, id)?;
        return Ok(serde_json::json!({ "kind": null }));
    }
    db.with(|_| Ok(()))?; // Locked: say so before taking it off the list.
    let (a, held) = s.take(person, id)?;
    let from = portal::name_of(app, a.from).unwrap_or_else(|| "Someone".into());
    let saved = match a.kind {
        Kind::Report => db
            .with(|c| sharing::save_report(c, &from, &a.report, a.expires_days, chrono::Utc::now()))
            .map(|r| serde_json::json!({ "kind": "report", "report": r })),
        Kind::Handoff => {
            let keep = keep.unwrap_or(Picks { intention: true, moments: true, writeup: true, rating: false, doses: true });
            db.with(|c| sharing::save_handoff(c, &from, &a.report, &keep, title.as_deref()))
                .map(|id| serde_json::json!({ "kind": "handoff", "experience_id": id }))
        }
    };
    match saved {
        Ok(v) => {
            s.accepted(held);
            Ok(v)
        }
        Err(e) => {
            s.put_back(held);
            Err(e)
        }
    }
}

pub fn shared_reports_in(db: &Db) -> Result<Vec<SharedReportRow>, String> {
    db.with(|c| sharing::list_reports(c, &sharing::stamp(chrono::Utc::now())))
}

pub fn shared_report_delete_in(db: &Db, id: i64) -> Result<(), String> {
    db.with(|c| sharing::delete_report(c, id))
}

#[tauri::command]
pub fn share_people(app: AppHandle, sharing: State<'_, Sharing>) -> Vec<SharePerson> {
    sharing.people(OWNER, &portal::everyone(&app))
}

#[tauri::command]
pub fn share_allow(app: AppHandle, sharing: State<'_, Sharing>, other: u32, allow: bool) -> Result<Vec<SharePerson>, String> {
    let all = portal::everyone(&app);
    sharing.allow(OWNER, other, allow, &all)?;
    Ok(sharing.people(OWNER, &all))
}

#[tauri::command]
pub fn share_preview(db: State<'_, Db>, experience_id: i64, kind: Kind, picks: Picks) -> Result<SharedReport, String> {
    share_build_in(&db, experience_id, kind, &picks)
}

#[tauri::command]
pub fn share_send(
    app: AppHandle,
    db: State<'_, Db>,
    experience_id: i64,
    to: u32,
    kind: Kind,
    picks: Picks,
    expires_days: Option<u32>,
) -> Result<u64, String> {
    share_send_in(&app, OWNER, &db, experience_id, to, kind, &picks, expires_days)
}

#[tauri::command]
pub fn share_sent(app: AppHandle, db: State<'_, Db>, experience_id: Option<i64>) -> Result<Vec<SentRow>, String> {
    share_sent_in(&app, OWNER, &db, experience_id)
}

#[tauri::command]
pub fn share_withdraw(app: AppHandle, db: State<'_, Db>, id: u64) -> Result<(), String> {
    share_withdraw_in(&app, OWNER, &db, id)
}

#[tauri::command]
pub fn share_inbox(app: AppHandle, sharing: State<'_, Sharing>) -> Vec<sharing::Incoming> {
    sharing.inbox(OWNER, |id| portal::name_of(&app, id))
}

#[tauri::command]
pub fn share_answer(
    app: AppHandle,
    db: State<'_, Db>,
    id: u64,
    accept: bool,
    keep: Option<Picks>,
    title: Option<String>,
) -> Result<serde_json::Value, String> {
    share_answer_in(&app, OWNER, &db, id, accept, keep, title)
}

#[tauri::command]
pub fn shared_reports(db: State<'_, Db>) -> Result<Vec<SharedReportRow>, String> {
    shared_reports_in(&db)
}

#[tauri::command]
pub fn shared_report_delete(db: State<'_, Db>, id: i64) -> Result<(), String> {
    shared_report_delete_in(&db, id)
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
