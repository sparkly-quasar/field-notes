// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Tagging someone else on this server in a dose (owner's request, 2026-10-07).
//!
//! Two people who have each said "they can tag me" may tag each other: when one
//! logs a dose, they can send a copy of it to the other. The other sees it on
//! their own device, can change anything about it, and adds it to their own
//! journal, or declines.
//!
//! ## What this never does
//!
//! - **It never reads or writes anyone's journal but the caller's.** Sending reads
//!   one dose from the sender's own journal, by its id, and copies only the dose
//!   itself (substance, amount, unit, route, time, form). Accepting writes nothing
//!   here: the recipient's phone logs the dose into their own journal through the
//!   usual `log_dose`, and then says so.
//! - **A pending tag is only ever in memory.** Nothing about a dose is written to
//!   this computer's disk outside the journals, so the computer's owner can't read
//!   who tagged whom with what. A restart drops pending tags, and the sender's list
//!   of what they sent with them.
//! - **The sender learns accepted or declined, nothing more.** Not what the other
//!   person changed, and not anything else in their journal (owner's choice).
//!
//! A tag remembers which of the sender's doses it came from, so a dose can be
//! tagged later by editing it: someone already tagged shows as tagged, and saving
//! an edit refreshes a tag they haven't answered yet instead of sending a second.
//!
//! Who allows whom *is* saved (`tagging.json`), as pairs of person ids and nothing
//! else, so the setting survives a restart.
//!
//! ## Plans
//!
//! The same two people can tag each other in a plan (owner's decision,
//! 2026-12-15), under the same rules: in memory only, and the sender learns
//! accepted or declined. What travels is chosen per plan ([`TaggedPlan`]): a
//! heads-up (its name and when it starts) unless the sender opts in to a copy
//! (also the setting, and what's planned when), and amounts only if they opt in
//! to those too. The intention, limits, prep list, notes and how it went never
//! travel. Untagging someone, or discarding the plan, takes back a tag they
//! haven't answered. One they added is theirs to keep.

use crate::db::DoseDetail;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Waiting tags one person can have, so nobody can fill another's memory.
const MAX_PENDING: usize = 50;
/// Sent tags kept per sender, newest first.
const MAX_SENT: usize = 20;

/// The dose, as it travels: only what the dose itself was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaggedDose {
    pub substance_name: String,
    pub amount: Option<f64>,
    pub unit: String,
    pub route: String,
    pub taken_at: String,
    #[serde(flatten)]
    pub detail: DoseDetail,
}

impl From<&crate::db::Dose> for TaggedDose {
    fn from(d: &crate::db::Dose) -> Self {
        TaggedDose {
            substance_name: d.substance_name.clone(),
            amount: d.amount,
            unit: d.unit.clone(),
            route: d.route.clone(),
            taken_at: d.taken_at.clone(),
            detail: d.detail.clone(),
        }
    }
}

/// A plan, as it travels. Built from the sender's saved plan by
/// [`crate::plans::shared`], never from what a request says it was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaggedPlan {
    pub title: String,
    pub starts_at: String,
    /// A copy, not only a heads-up: `setting` and `doses` are filled in.
    pub copy: bool,
    /// The copy includes amounts.
    pub amounts: bool,
    pub setting: String,
    pub doses: Vec<crate::plans::PlannedDose>,
}

struct PendingPlan {
    id: u64,
    from: u32,
    to: u32,
    plan: TaggedPlan,
}

struct SentPlan {
    id: u64,
    from: u32,
    to: u32,
    /// The sender's plan, in the sender's journal.
    plan_id: i64,
    at: u64,
    status: TagStatus,
}

/// A plan tag waiting for me. `from` is their id, to tag them back in my copy.
#[derive(Serialize, Debug)]
pub struct IncomingPlanTag {
    pub id: u64,
    pub from: u32,
    pub from_name: String,
    pub plan: TaggedPlan,
}

/// A plan tag I sent, and what became of it.
#[derive(Serialize, Debug)]
pub struct SentPlanTag {
    pub id: u64,
    pub to: u32,
    pub to_name: String,
    pub plan_id: i64,
    pub at: u64,
    pub status: TagStatus,
}

struct Pending {
    id: u64,
    from: u32,
    to: u32,
    dose: TaggedDose,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TagStatus {
    Waiting,
    Accepted,
    Declined,
}

struct Sent {
    id: u64,
    from: u32,
    to: u32,
    /// The sender's dose, in the sender's journal.
    dose_id: i64,
    substance_name: String,
    taken_at: String,
    at: u64,
    status: TagStatus,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    /// `(a, b)`: a lets b tag them.
    allows: Vec<(u32, u32)>,
    /// What everyone else sees the owner as. The owner has no name otherwise.
    #[serde(default)]
    owner_name: String,
}

/// Someone else on this server, as the tagging settings show them.
#[derive(Serialize, Debug, PartialEq)]
pub struct TagPerson {
    pub id: u32,
    pub name: String,
    /// I let them tag me.
    pub you_allow: bool,
    /// They let me tag them.
    pub they_allow: bool,
}

/// A tag waiting for me.
#[derive(Serialize, Debug)]
pub struct IncomingTag {
    pub id: u64,
    pub from_name: String,
    pub dose: TaggedDose,
}

/// A tag I sent, and what became of it.
#[derive(Serialize, Debug)]
pub struct SentTag {
    pub id: u64,
    /// Who it went to, to match against [`TagPerson::id`].
    pub to: u32,
    pub to_name: String,
    /// Which of my doses it was.
    pub dose_id: i64,
    pub substance_name: String,
    pub taken_at: String,
    pub at: u64,
    pub status: TagStatus,
}

pub struct Tagging {
    file: PathBuf,
    saved: Mutex<Saved>,
    pending: Mutex<Vec<Pending>>,
    sent: Mutex<Vec<Sent>>,
    plan_pending: Mutex<Vec<PendingPlan>>,
    plan_sent: Mutex<Vec<SentPlan>>,
    next: Mutex<u64>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The owner, as others see them, when they haven't given a name.
pub const OWNER_FALLBACK: &str = "Server owner";

impl Tagging {
    pub fn load(file: PathBuf) -> Self {
        let saved = std::fs::read_to_string(&file)
            .ok()
            .and_then(|s| serde_json::from_str::<Saved>(&s).ok())
            .unwrap_or_default();
        // Ids only need to be unique while the server runs; start somewhere a
        // guess from an earlier run won't land on.
        let seed = now().wrapping_mul(1000);
        Tagging {
            file,
            saved: Mutex::new(saved),
            pending: Mutex::new(vec![]),
            sent: Mutex::new(vec![]),
            plan_pending: Mutex::new(vec![]),
            plan_sent: Mutex::new(vec![]),
            next: Mutex::new(seed),
        }
    }

    fn save(&self, s: &Saved) -> Result<(), String> {
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.file).map_err(|e| e.to_string())
    }

    pub fn owner_name(&self) -> String {
        let n = self.saved.lock().unwrap().owner_name.clone();
        if n.is_empty() { OWNER_FALLBACK.to_string() } else { n }
    }

    pub fn set_owner_name(&self, name: &str) -> Result<String, String> {
        let name: String = name.trim().chars().take(40).collect();
        let mut s = self.saved.lock().unwrap();
        s.owner_name = name;
        self.save(&s)?;
        drop(s);
        Ok(self.owner_name())
    }

    fn allows(s: &Saved, a: u32, b: u32) -> bool {
        s.allows.contains(&(a, b))
    }

    /// Both have said yes.
    pub fn linked(&self, a: u32, b: u32) -> bool {
        let s = self.saved.lock().unwrap();
        a != b && Self::allows(&s, a, b) && Self::allows(&s, b, a)
    }

    /// Everyone else on the server, with who allows whom. `everyone` is every
    /// person on the server with their name, the owner included.
    pub fn people(&self, me: u32, everyone: &[(u32, String)]) -> Vec<TagPerson> {
        let s = self.saved.lock().unwrap();
        everyone
            .iter()
            .filter(|(id, _)| *id != me)
            .map(|(id, name)| TagPerson {
                id: *id,
                name: name.clone(),
                you_allow: Self::allows(&s, me, *id),
                they_allow: Self::allows(&s, *id, me),
            })
            .collect()
    }

    /// Let `other` tag me, or stop. Stopping also drops anything they'd sent me
    /// that I hadn't answered, as declined.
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
            let dropped: Vec<u64> = {
                let mut p = self.pending.lock().unwrap();
                let ids = p.iter().filter(|t| t.from == other && t.to == me).map(|t| t.id).collect();
                p.retain(|t| !(t.from == other && t.to == me));
                ids
            };
            self.mark(&dropped, TagStatus::Declined);
            let dropped: Vec<u64> = {
                let mut p = self.plan_pending.lock().unwrap();
                let ids = p.iter().filter(|t| t.from == other && t.to == me).map(|t| t.id).collect();
                p.retain(|t| !(t.from == other && t.to == me));
                ids
            };
            self.mark_plans(&dropped, TagStatus::Declined);
        }
        Ok(())
    }

    /// Send a copy of my dose `dose_id` to each of `to`. Everyone must be linked.
    /// Someone already holding a tag for it that they haven't answered gets this
    /// version in its place; someone who added it already is skipped; someone who
    /// declined it gets a new one. Returns how many were sent or refreshed.
    pub fn send(&self, from: u32, to: &[u32], dose_id: i64, dose: TaggedDose) -> Result<usize, String> {
        if to.is_empty() {
            return Err("Pick someone to tag.".into());
        }
        if to.iter().any(|t| !self.linked(from, *t)) {
            return Err("You can only tag someone who has also let you tag them.".into());
        }
        let mut pending = self.pending.lock().unwrap();
        let mut sent = self.sent.lock().unwrap();
        let mut next = self.next.lock().unwrap();
        let mut n = 0;
        let mut added = 0;
        let mut seen = vec![];
        for &t in to {
            if seen.contains(&t) {
                continue;
            }
            seen.push(t);
            // The newest tag of this dose to them says what they've done with it.
            if let Some(s) = sent.iter_mut().find(|s| s.from == from && s.to == t && s.dose_id == dose_id) {
                match s.status {
                    TagStatus::Accepted => {
                        added += 1;
                        continue;
                    }
                    TagStatus::Waiting => {
                        if let Some(p) = pending.iter_mut().find(|p| p.id == s.id) {
                            p.dose = dose.clone();
                            s.substance_name = dose.substance_name.clone();
                            s.taken_at = dose.taken_at.clone();
                            n += 1;
                            continue;
                        }
                    }
                    TagStatus::Declined => {}
                }
            }
            if pending.iter().filter(|p| p.to == t).count() >= MAX_PENDING {
                continue;
            }
            *next += 1;
            pending.push(Pending { id: *next, from, to: t, dose: dose.clone() });
            sent.insert(0, Sent {
                id: *next,
                from,
                to: t,
                dose_id,
                substance_name: dose.substance_name.clone(),
                taken_at: dose.taken_at.clone(),
                at: now(),
                status: TagStatus::Waiting,
            });
            n += 1;
        }
        // Keep only the newest few per sender.
        let mut per: std::collections::HashMap<u32, usize> = Default::default();
        sent.retain(|s| {
            let c = per.entry(s.from).or_default();
            *c += 1;
            *c <= MAX_SENT
        });
        if n == 0 && added == 0 {
            return Err("They have too many tags waiting already.".into());
        }
        Ok(n)
    }

    /// What's waiting for me, from people I still allow.
    pub fn inbox(&self, me: u32, name: impl Fn(u32) -> Option<String>) -> Vec<IncomingTag> {
        let p = self.pending.lock().unwrap();
        p.iter()
            .filter(|t| t.to == me)
            .filter_map(|t| Some(IncomingTag { id: t.id, from_name: name(t.from)?, dose: t.dose.clone() }))
            .collect()
    }

    /// Accept or decline one of my tags. Accepting means my phone has already put
    /// the dose in my journal; nothing here touches it.
    pub fn answer(&self, me: u32, id: u64, accept: bool) -> Result<(), String> {
        let mut p = self.pending.lock().unwrap();
        let before = p.len();
        p.retain(|t| !(t.id == id && t.to == me));
        if p.len() == before {
            return Err("That tag is no longer waiting.".into());
        }
        drop(p);
        self.mark(&[id], if accept { TagStatus::Accepted } else { TagStatus::Declined });
        Ok(())
    }

    fn mark(&self, ids: &[u64], status: TagStatus) {
        for s in self.sent.lock().unwrap().iter_mut().filter(|s| ids.contains(&s.id)) {
            s.status = status;
        }
    }

    /// What I sent recently, and whether each was accepted.
    pub fn sent(&self, me: u32, name: impl Fn(u32) -> Option<String>) -> Vec<SentTag> {
        self.sent
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.from == me)
            .filter_map(|s| {
                Some(SentTag {
                    id: s.id,
                    to: s.to,
                    to_name: name(s.to)?,
                    dose_id: s.dose_id,
                    substance_name: s.substance_name.clone(),
                    taken_at: s.taken_at.clone(),
                    at: s.at,
                    status: s.status,
                })
            })
            .collect()
    }

    /// Someone left the server: forget everything about them.
    pub fn forget(&self, id: u32) {
        let mut s = self.saved.lock().unwrap();
        s.allows.retain(|(a, b)| *a != id && *b != id);
        let _ = self.save(&s);
        drop(s);
        self.pending.lock().unwrap().retain(|t| t.from != id && t.to != id);
        self.sent.lock().unwrap().retain(|t| t.from != id && t.to != id);
        self.plan_pending.lock().unwrap().retain(|t| t.from != id && t.to != id);
        self.plan_sent.lock().unwrap().retain(|t| t.from != id && t.to != id);
    }

    // ---------- plans ----------

    /// Tag `to` in my plan `plan_id`: everyone in `to` must be linked. Someone
    /// whose tag is still waiting gets this version in its place; someone who
    /// added it already is skipped; someone who declined gets a new one (the
    /// screen only asks for that when the person taps "Tag again"). A waiting tag
    /// to anyone *not* in `to` is taken back: they were untagged. Returns how
    /// many were sent or refreshed.
    pub fn send_plan(&self, from: u32, to: &[u32], plan_id: i64, plan: TaggedPlan) -> Result<usize, String> {
        if to.iter().any(|t| !self.linked(from, *t)) {
            return Err("You can only tag someone who has also let you tag them.".into());
        }
        let mut pending = self.plan_pending.lock().unwrap();
        let mut sent = self.plan_sent.lock().unwrap();
        let mut next = self.next.lock().unwrap();
        let gone: Vec<u64> = sent
            .iter()
            .filter(|s| s.from == from && s.plan_id == plan_id && s.status == TagStatus::Waiting && !to.contains(&s.to))
            .map(|s| s.id)
            .collect();
        pending.retain(|p| !gone.contains(&p.id));
        sent.retain(|s| !gone.contains(&s.id));

        let (mut n, mut full) = (0, 0);
        let mut seen = vec![];
        for &t in to {
            if seen.contains(&t) {
                continue;
            }
            seen.push(t);
            if let Some(s) = sent.iter().find(|s| s.from == from && s.to == t && s.plan_id == plan_id) {
                match s.status {
                    TagStatus::Accepted => continue,
                    TagStatus::Waiting => {
                        if let Some(p) = pending.iter_mut().find(|p| p.id == s.id) {
                            p.plan = plan.clone();
                            n += 1;
                            continue;
                        }
                    }
                    TagStatus::Declined => {}
                }
            }
            if pending.iter().filter(|p| p.to == t).count() >= MAX_PENDING {
                full += 1;
                continue;
            }
            *next += 1;
            pending.push(PendingPlan { id: *next, from, to: t, plan: plan.clone() });
            sent.insert(0, SentPlan { id: *next, from, to: t, plan_id, at: now(), status: TagStatus::Waiting });
            n += 1;
        }
        // Keep the newest few answered ones per sender; a waiting one stays, so
        // it can still be refreshed or taken back.
        let mut per: std::collections::HashMap<u32, usize> = Default::default();
        sent.retain(|s| {
            let c = per.entry(s.from).or_default();
            *c += 1;
            s.status == TagStatus::Waiting || *c <= MAX_SENT
        });
        if full > 0 && n == 0 {
            return Err("They have too many tags waiting already.".into());
        }
        Ok(n)
    }

    /// My plan was discarded: take back every tag of it still waiting, and
    /// forget what became of the rest.
    pub fn withdraw_plan(&self, from: u32, plan_id: i64) {
        let mut sent = self.plan_sent.lock().unwrap();
        let ids: Vec<u64> = sent.iter().filter(|s| s.from == from && s.plan_id == plan_id).map(|s| s.id).collect();
        sent.retain(|s| !ids.contains(&s.id));
        self.plan_pending.lock().unwrap().retain(|p| !ids.contains(&p.id));
    }

    /// Plans waiting for me, from people I still allow.
    pub fn plan_inbox(&self, me: u32, name: impl Fn(u32) -> Option<String>) -> Vec<IncomingPlanTag> {
        let p = self.plan_pending.lock().unwrap();
        p.iter()
            .filter(|t| t.to == me)
            .filter_map(|t| Some(IncomingPlanTag { id: t.id, from: t.from, from_name: name(t.from)?, plan: t.plan.clone() }))
            .collect()
    }

    /// Accept or decline a plan tag. Accepting means my device has already saved
    /// my own copy, in my own journal; nothing here touches it.
    pub fn plan_answer(&self, me: u32, id: u64, accept: bool) -> Result<(), String> {
        let mut p = self.plan_pending.lock().unwrap();
        let before = p.len();
        p.retain(|t| !(t.id == id && t.to == me));
        if p.len() == before {
            return Err("That tag is no longer waiting.".into());
        }
        drop(p);
        self.mark_plans(&[id], if accept { TagStatus::Accepted } else { TagStatus::Declined });
        Ok(())
    }

    fn mark_plans(&self, ids: &[u64], status: TagStatus) {
        for s in self.plan_sent.lock().unwrap().iter_mut().filter(|s| ids.contains(&s.id)) {
            s.status = status;
        }
    }

    /// Plan tags I sent, and what became of each.
    pub fn plan_sent(&self, me: u32, name: impl Fn(u32) -> Option<String>) -> Vec<SentPlanTag> {
        self.plan_sent
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.from == me)
            .filter_map(|s| {
                Some(SentPlanTag { id: s.id, to: s.to, to_name: name(s.to)?, plan_id: s.plan_id, at: s.at, status: s.status })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(name: &str) -> Tagging {
        let dir = std::env::temp_dir().join(format!("fn-tagging-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Tagging::load(dir.join("tagging.json"))
    }

    fn everyone() -> Vec<(u32, String)> {
        vec![(1, "Owner".into()), (2, "Sam".into()), (3, "Kit".into())]
    }

    fn kratom() -> TaggedDose {
        TaggedDose {
            substance_name: "kratom".into(),
            amount: Some(3.0),
            unit: "g".into(),
            route: "oral".into(),
            taken_at: "2026-10-07T20:00:00Z".into(),
            detail: DoseDetail { form: "leaf".into(), ..Default::default() },
        }
    }

    fn name(id: u32) -> Option<String> {
        everyone().into_iter().find(|(i, _)| *i == id).map(|(_, n)| n)
    }

    #[test]
    fn tagging_needs_both_to_say_yes() {
        let t = fresh("mutual");
        let all = everyone();
        assert!(t.send(1, &[2], 7, kratom()).is_err());
        t.allow(2, 1, true, &all).unwrap();
        assert!(t.send(1, &[2], 7, kratom()).is_err(), "one side isn't enough");
        t.allow(1, 2, true, &all).unwrap();
        assert_eq!(t.send(1, &[2], 7, kratom()).unwrap(), 1);
        // Kit never agreed.
        assert!(t.send(1, &[2, 3], 7, kratom()).is_err());
        assert!(t.allow(1, 1, true, &all).is_err());
        assert!(t.allow(1, 9, true, &all).is_err());
    }

    #[test]
    fn a_tag_reaches_only_its_recipient_and_the_sender_learns_only_the_answer() {
        let t = fresh("flow");
        let all = everyone();
        for (a, b) in [(1, 2), (2, 1), (1, 3), (3, 1)] {
            t.allow(a, b, true, &all).unwrap();
        }
        t.send(1, &[2], 7, kratom()).unwrap();
        assert!(t.inbox(3, name).is_empty(), "Kit sees nothing meant for Sam");
        assert!(t.inbox(1, name).is_empty());
        let inbox = t.inbox(2, name);
        assert_eq!(inbox.len(), 1);
        assert_eq!(inbox[0].from_name, "Owner");
        assert_eq!(inbox[0].dose, kratom());

        // Only the recipient can answer it.
        assert!(t.answer(3, inbox[0].id, true).is_err());
        assert!(t.answer(1, inbox[0].id, true).is_err());
        assert_eq!(t.sent(1, name)[0].status, TagStatus::Waiting);
        t.answer(2, inbox[0].id, true).unwrap();
        assert!(t.inbox(2, name).is_empty());
        assert!(t.answer(2, inbox[0].id, false).is_err(), "answered once");
        let sent = t.sent(1, name);
        assert_eq!((sent[0].to_name.as_str(), sent[0].status), ("Sam", TagStatus::Accepted));
        assert!(t.sent(2, name).is_empty());
    }

    #[test]
    fn tagging_a_dose_again_after_editing_it_never_doubles_up() {
        let t = fresh("edit");
        let all = everyone();
        for (a, b) in [(1, 2), (2, 1), (1, 3), (3, 1)] {
            t.allow(a, b, true, &all).unwrap();
        }
        t.send(1, &[2], 7, kratom()).unwrap();

        // Edited, then saved with Sam still tagged and Kit added: Sam's waiting
        // tag now holds the edit, and Kit gets one of their own.
        let mut edited = kratom();
        edited.amount = Some(4.0);
        assert_eq!(t.send(1, &[2, 3], 7, edited.clone()).unwrap(), 2);
        let sam = t.inbox(2, name);
        assert_eq!(sam.len(), 1, "refreshed, not sent twice");
        assert_eq!(sam[0].dose, edited);
        assert_eq!(t.inbox(3, name)[0].dose, edited);
        let sent = t.sent(1, name);
        assert_eq!(sent.len(), 2);
        assert!(sent.iter().all(|s| s.dose_id == 7));
        assert_eq!(sent.iter().map(|s| s.to).collect::<Vec<_>>(), [3, 2]);

        // Sam added it, Kit declined: Sam isn't sent it again, Kit can be.
        t.answer(2, sam[0].id, true).unwrap();
        let kit = t.inbox(3, name)[0].id;
        t.answer(3, kit, false).unwrap();
        assert_eq!(t.send(1, &[2], 7, kratom()).unwrap(), 0);
        assert!(t.inbox(2, name).is_empty());
        assert_eq!(t.send(1, &[3], 7, kratom()).unwrap(), 1);
        assert_eq!(t.inbox(3, name).len(), 1);

        // Another dose is another tag.
        assert_eq!(t.send(1, &[2], 8, kratom()).unwrap(), 1);
        assert_eq!(t.inbox(2, name).len(), 1);
    }

    #[test]
    fn withdrawing_permission_drops_what_was_waiting() {
        let t = fresh("withdraw");
        let all = everyone();
        t.allow(1, 2, true, &all).unwrap();
        t.allow(2, 1, true, &all).unwrap();
        t.send(1, &[2], 7, kratom()).unwrap();
        t.allow(2, 1, false, &all).unwrap();
        assert!(t.inbox(2, name).is_empty());
        assert_eq!(t.sent(1, name)[0].status, TagStatus::Declined);
        assert!(t.send(1, &[2], 7, kratom()).is_err());
    }

    #[test]
    fn only_who_allows_whom_is_saved_never_a_dose() {
        let t = fresh("saved");
        let all = everyone();
        t.allow(1, 2, true, &all).unwrap();
        t.allow(2, 1, true, &all).unwrap();
        t.send(1, &[2], 7, kratom()).unwrap();
        let on_disk = std::fs::read_to_string(&t.file).unwrap();
        assert!(!on_disk.contains("kratom") && !on_disk.contains("2026"), "{on_disk}");
        // After a restart the permission holds and the pending tag is gone.
        let again = Tagging::load(t.file.clone());
        assert!(again.linked(1, 2));
        assert!(again.inbox(2, name).is_empty());
    }

    fn forest(copy: bool, amounts: bool) -> TaggedPlan {
        TaggedPlan {
            title: "Forest walk".into(),
            starts_at: "2026-12-19T20:00:00Z".into(),
            copy,
            amounts,
            setting: String::new(),
            doses: vec![],
        }
    }

    fn linked_three(name: &str) -> Tagging {
        let t = fresh(name);
        let all = everyone();
        for (a, b) in [(1, 2), (2, 1), (1, 3), (3, 1)] {
            t.allow(a, b, true, &all).unwrap();
        }
        t
    }

    #[test]
    fn a_plan_tag_needs_both_to_say_yes_and_reaches_only_its_recipient() {
        let t = fresh("plan-mutual");
        let all = everyone();
        assert!(t.send_plan(1, &[2], 4, forest(false, false)).is_err());
        t.allow(2, 1, true, &all).unwrap();
        assert!(t.send_plan(1, &[2], 4, forest(false, false)).is_err(), "one side isn't enough");
        t.allow(1, 2, true, &all).unwrap();
        assert_eq!(t.send_plan(1, &[2], 4, forest(false, false)).unwrap(), 1);
        assert!(t.plan_inbox(3, name).is_empty());
        let inbox = t.plan_inbox(2, name);
        assert_eq!((inbox.len(), inbox[0].from, inbox[0].from_name.as_str()), (1, 1, "Owner"));
        assert!(t.plan_answer(3, inbox[0].id, true).is_err(), "only Sam can answer");
        t.plan_answer(2, inbox[0].id, true).unwrap();
        let sent = t.plan_sent(1, name);
        assert_eq!((sent[0].plan_id, sent[0].status), (4, TagStatus::Accepted));
        assert!(t.plan_sent(2, name).is_empty());
        // Dose tags and plan tags are separate.
        assert!(t.inbox(2, name).is_empty());
    }

    #[test]
    fn saving_a_plan_again_refreshes_untags_and_never_doubles_up() {
        let t = linked_three("plan-edit");
        t.send_plan(1, &[2, 3], 4, forest(false, false)).unwrap();
        // Saved again as a copy: both waiting tags now hold the copy, not a second.
        assert_eq!(t.send_plan(1, &[2, 3], 4, forest(true, false)).unwrap(), 2);
        assert_eq!(t.plan_inbox(2, name).len(), 1);
        assert!(t.plan_inbox(2, name)[0].plan.copy);
        // Kit untagged: their waiting tag is taken back, and forgotten.
        t.send_plan(1, &[2], 4, forest(true, false)).unwrap();
        assert!(t.plan_inbox(3, name).is_empty());
        assert_eq!(t.plan_sent(1, name).iter().map(|s| s.to).collect::<Vec<_>>(), [2]);
        // Sam added it: not sent again, and untagging can't take it back.
        let id = t.plan_inbox(2, name)[0].id;
        t.plan_answer(2, id, true).unwrap();
        assert_eq!(t.send_plan(1, &[2], 4, forest(true, true)).unwrap(), 0);
        t.send_plan(1, &[], 4, forest(true, true)).unwrap();
        assert_eq!(t.plan_sent(1, name)[0].status, TagStatus::Accepted);
        // Kit declined a new one; asked again, they get another.
        t.send_plan(1, &[3], 4, forest(false, false)).unwrap();
        let kit = t.plan_inbox(3, name)[0].id;
        t.plan_answer(3, kit, false).unwrap();
        assert_eq!(t.send_plan(1, &[3], 4, forest(false, false)).unwrap(), 1);
        // Another plan is another tag.
        assert_eq!(t.send_plan(1, &[2], 5, forest(false, false)).unwrap(), 1);
    }

    #[test]
    fn discarding_a_plan_or_withdrawing_permission_takes_back_what_was_waiting() {
        let t = linked_three("plan-withdraw");
        t.send_plan(1, &[2, 3], 4, forest(false, false)).unwrap();
        t.withdraw_plan(1, 4);
        assert!(t.plan_inbox(2, name).is_empty() && t.plan_inbox(3, name).is_empty());
        assert!(t.plan_sent(1, name).is_empty());

        t.send_plan(1, &[2], 4, forest(false, false)).unwrap();
        t.allow(2, 1, false, &everyone()).unwrap();
        assert!(t.plan_inbox(2, name).is_empty());
        assert_eq!(t.plan_sent(1, name)[0].status, TagStatus::Declined);
        assert!(t.send_plan(1, &[2], 4, forest(false, false)).is_err());

        t.send_plan(1, &[3], 4, forest(false, false)).unwrap();
        t.forget(3);
        assert!(t.plan_inbox(3, name).is_empty());
    }

    #[test]
    fn a_plan_tag_is_never_written_to_disk() {
        let t = linked_three("plan-saved");
        t.send_plan(1, &[2], 4, forest(true, true)).unwrap();
        let on_disk = std::fs::read_to_string(&t.file).unwrap();
        assert!(!on_disk.contains("Forest") && !on_disk.contains("2026"), "{on_disk}");
        assert!(Tagging::load(t.file.clone()).plan_inbox(2, name).is_empty());
    }

    #[test]
    fn someone_leaving_takes_their_tags_with_them() {
        let t = fresh("forget");
        let all = everyone();
        t.allow(1, 2, true, &all).unwrap();
        t.allow(2, 1, true, &all).unwrap();
        t.send(2, &[1], 7, kratom()).unwrap();
        t.forget(2);
        assert!(t.inbox(1, name).is_empty());
        assert!(!t.linked(1, 2));
    }
}
