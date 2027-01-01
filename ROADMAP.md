# Field Notes — Roadmap

**Field Notes** is an offline, private harm-reduction journal & trip-sitting
workstation for psychonauts and all other explorers. It runs entirely on-device
(Tauri + Svelte), and is licensed **PolyForm Noncommercial 1.0.0**
(free for non-commercial use; commercial use requires a contract with the author).

> This file is the durable reference for where the project stands and what's next
> — start here when picking the project back up in a new session.

Repo: `sparkly-quasar/field-notes` (public). Built on the same stack as its
sibling project **`sparkly-quasar/cairn`**.

---

## Data trust: the host can't read anyone else's journal (owner's goal, 2026-12-15)

The aim, in the owner's words: the server host can't read anyone else's journal
unless it's something shared (a tag, or future social features). It matters
most for the longer-term picture of community organisations hosting servers
that members use from a mobile app. `docs/PRIVACY.md` is the plain-language
account of where this stands; keep it true whenever anything here changes.

### Phase 0: shorten the window (shipped in v0.42.0)

- **Lock my journal now,** from the person's own phone (`person_lock`, phones of
  people other than the owner only, answers while locked).
- **Idle auto-lock** (people.rs rule 6): a journal nobody has read or written for
  `lock_after` minutes locks itself, checked every minute. Each person picks 1,
  8 or 24 hours or "only on a restart"; 8 hours unless they choose. Pings and
  other `LOCKED_OK` calls don't count as use. A journal kept unlocked in the
  keychain stays open, except on a community server.
- **Community hosting** (`ServerPrefs::community_hosting`, people.rs rule 7): no
  password is ever kept in the keychain (turning it on forgets any that were),
  and "only on a restart" isn't offered.
- **`docs/PRIVACY.md`,** linked from the README and from People in Settings.

Considered and left out: making a community server refuse the operator their
own journal. It doesn't change what the operator can read of anyone else's, and
it would change the desktop app throughout. Revisit if operators asking for it
turns out to be a real thing.

### Phase 1: decrypt only on the person's device (design, needs the signed app)

What Phase 0 can't fix all comes from decrypting on the server: the password
reaches it, the open journal sits in its memory, and the phone page it serves
could be modified. The fix is end-to-end encryption: the phone holds the key,
the server stores and syncs ciphertext and never sees the password.

- **Prerequisite: a signed mobile app** from an app store, so the code that
  decrypts doesn't come from the server. Doing E2E inside the served `/m` page
  would be theatre, since the server could serve a page that leaks the key.
- **What moves to the phone:** the journal (or an encrypted log of changes the
  server relays), stats, search and the checks that read history. The wasm core
  already runs the checks on the phone, which makes this less of a rewrite than
  it sounds.
- **Open questions:** sync and conflict model across a person's devices; how a
  laptop joins (it would hold the key too); recovery (the code from v0.47.0, made
  and used on the phone instead); what the operator's own journal does.
- **Metadata stays visible** to the server even then (who, when, how much).
  Reduce what's stored, and say so in PRIVACY.md, rather than promise otherwise.

### Phase 2: sharing on public keys (after Phase 1)

Tags, shared trip reports and sitter handoffs encrypted to the recipients'
public keys rather than readable by the server. The social features above
should be built so they can move to this without changing what people see.

---

## Removed in v0.42.0: the Companion and AI text import (owner's decision, 2026-12-15)

The local AI is gone: the Companion chat (desktop Talk tab, phone Talk, the
live screen's chat), AI "Import from text", Ollama install and model
management, the RAM/speed check (`compute.rs`), the evaluation harness, and
the crisis scan that only ever read what was typed to the Companion.

**Why:** the owner didn't use it, and nobody asked for it. It was also the
heaviest part of the app to maintain (installers, model choices, an eval
harness), and its quality rested on a model and hardware the app doesn't control.

**What stays:** **Get help now** and its fixed contact list (`crisis.rs`, now
only that), the interaction checker, the dose reference, and **Paste a trip
log**, which reads timed logs with no model. Journal writing was never scanned
and still isn't.

**Compatibility:** the portal still answers `companion_enabled` with `false`, so
a phone running an older cached page hides its chat instead of erroring. Field
Notes doesn't uninstall Ollama or its models; the changelog tells people how.

The history below is left as it was written; Companion items in it describe
what was, not what's planned.

---

## Planned next: social features (owner's decisions, 2026-12-09)

Who a server holds today is usually partners, a household or a group of friends.
Later it could be a larger trusted community, even a medicine community hosting
one for its members. Everything below is designed to hold at that larger size
too, where power between people is less even and coercion is a real risk.

**Binding decisions:**

- **No stats sharing.** Stats is someone's pattern of use on one screen; sharing
  it is what monitoring looks like, especially when one person owns the computer.
  Not built, not as an opt-in either. Someone who wants support can share a
  write-up they chose to write.
- **One person at a time, with consent, as a copy.** Nothing is broadcast to the
  whole server, except a bad-batch alert a person chooses to send (below).
  The recipient allows it first, the same way tagging works, and what arrives
  is a copy in their own journal: no feature reads anyone's journal but the
  caller's.
- **Doses and amounts are left out by default, and always offered.** Per share,
  one tick away.
- **No feed, likes, reactions, read receipts or counts.** The sender learns
  accepted or declined, nothing more, like a tag.
- **Nothing shared is scanned or counted.** A report someone shared with you is
  never read by the crisis layer, never in your Stats, Today, combination checks
  or the Companion. "The app doesn't read over your shoulder" covers other
  people's words in your journal too.
- **The server owner sees no content.** Anything waiting to be accepted is kept
  only in memory, as tags are.

### 1. Share a trip report (✅ shipped in v0.43.0)

From a finished experience, **Share with someone here…** picks one person on the
server who has allowed it ("Let {name} share trip reports with me", its own
consent, separate from tagging; saved as pairs of person ids in `sharing.json`).

- **Choose what goes.** The PDF picker's parts (intention and setting, moments,
  write-up, rating) plus **doses, unticked by default**. **Preview** shows exactly
  what they'll see: the server builds it from the sender's journal with the same
  function that builds what's sent (`sharing::build`), and the screen renders it
  with the same component the recipient reads it in.
- **A line about other people,** on the preview, every time: "Anyone named in
  this will be visible to {name}."
- **Waiting copies live only in memory** (`MAX_PENDING` 20 per person). The
  sender's own journal keeps a content-free line per send (`shares_sent`: who,
  which entry, when, status), so after a restart their list says "Not delivered:
  the server restarted before they answered. Send again?" A waiting one can be
  taken back, and deleting the entry takes back anything of it still waiting.
- **Accepting** saves it under **Shared with me**, the `shared_reports` table in
  the recipient's journal, never an experience. They can delete it whenever they
  like (securely, as below). Declining keeps nothing.

**Expiry ("self-destruct"), owner's request.** 1 day, 1 week or 30 days after
accepting (default: kept). Built as designed:

- **Said on both ends.** The sender reads "It disappears from their Field Notes
  on that day. It can't stop them copying, screenshotting or photographing it
  while it's there." The recipient sees "If you accept it, it disappears from
  your Field Notes 1 week later" on the offer, and a countdown once kept.
- **Enforced by the recipient's journal:** `expires_at` per row; reads never
  return an expired row; expired rows are deleted on every `db::open` (which is
  every unlock) and every read, with `secure_delete` and a truncating WAL
  checkpoint. A test reads the file's bytes to check the text is gone.
- **No back doors:** shared reports aren't experiences, so Obsidian export,
  entry export, PDF and "Sync journal to server" never see them. `db::backup_to`
  (both the desktop backup and a person's downloaded backup) deletes every
  expiring row from the copy, securely, and vacuums it before handing it over.

**Calls made while building (owner to confirm):**

- **Consent is one-way.** Sam allowing Ari lets Ari send to Sam, not the reverse.
  Tagging is mutual because a tag asks something of both; a share is only received.
- **The consent toggles live under Journal → Shared** (phone segment, desktop
  toolbar), with the inbox and the kept reports, not in Settings.
- **Only finished trip reports go.** Not live ones, and not plain notes.
- **A sit can't be shared on as a report,** only handed to the person sat for:
  its doses are someone else's.
- **No PDF or export of a shared report at all,** expiring or not. Simpler than
  excluding only the expiring ones, and it's someone else's writing.

**Still open:** a "view once" option (not built; leaning no, it pressures reading
at a bad moment); "unsend" after acceptance (not built: it needs a message that
survives a restart). Also: an expired row lingers in the file until the journal
is next opened or the list is read; a minute timer like `lock_idle` could purge
open journals too.

### 2. Sitter handoff (✅ shipped in v0.43.0)

A trip report kept while sitting for someone holds their doses as theirs. When
that person is on the server and allows shares, **Send to the person you sat
for** offers them the record, through the same picker and preview: their doses,
its moments, intention and setting, and the sitter's notes. **Doses are ticked
here** (owner's decision, 2026-12-09). For someone not on the server, the entry's
PDF already covers it.

- **Accepting** shows the whole record first; they can untick doses, moments,
  intention and setting or the sitter's notes, and change the title. It's saved
  as a finished experience in their own journal (`sharing::save_handoff`, one
  transaction), not marked as sat-for, so its doses count as theirs. No expiry.
  It then opens like any entry, to change anything.
- **The sitter's notes are marked as theirs** in the write-up: "{name} sat for
  you and kept this record. Their notes: …".
- **The sitter's rating never goes:** how it went is the person's to say.
- Nothing in the sitter's journal changes; the sitter learns only "Added to
  their journal".

### 3. Shared experience (later)

For a group session or ceremony: one person starts a thread for the event and
invites the others who were there; each adds their own report, chosen the same
way, visible only to those who joined. First version: a multi-recipient share
tied to an event id (every member gets a copy), so it needs no new storage
model. A real shared space would need a group key among participants, which is
a separate design. Leaving removes your report from what the others are shown
next time they open it, and the app says plainly that it can't recall what's
been read. Care needed around facilitators: nobody, by role, sees more than
what was shared with them.

### 4. Bad-batch alerts (later, owner's request)

A person on the server warns everyone else on it about something in circulation
that isn't what it was sold as, or is much stronger than expected. **Always
person-initiated** (owner's decision, 2026-12-09): someone writes and sends it,
others receive it. The app never raises one on its own and never matches alerts
against anyone's doses.

- **What it holds:**
  - what it was sold as;
  - how it looks (pill colour, stamp, powder), optional;
  - how it was found out: lab result, reagent, test strip, or suspected from
    effects;
  - **a short statement in their own words, required**: what happened and why
    they think so ("two of us felt it far stronger than usual within ten
    minutes", "the strip lit up"). The owner's reason: so people can weigh it
    themselves. A minimum of a sentence; the form says what it's for;
  - a coarse area, optional, and the date it's sent.
  - **No names of people or sellers**, with a line saying why next to the
    statement field.
- **Who:** **anyone on the server can send one** (owner's decision, 2026-12-09;
  larger servers may want the owner to choose who can, later). Everyone else on
  the server receives it; each person can turn receiving off in their settings.
  Recipients aren't shown who sent it, and the server keeps no record of who
  did.
- **How it's shown:** in full on Today, the statement first and the "how it was
  found out" beside it, so the evidence is what people read rather than a
  verdict. A calm note, never an alarm, and it says it's one person's report.
- **It ages out** (30 days by default) and the sender can withdraw it. Alerts
  aren't anyone's journal data, so they're saved on the server (`alerts.json`)
  without a sender, and survive a restart, unlike tags. A limit on how often one
  device can send.
- **Wording:** never imply that something without an alert is safe, the same
  rule as the interaction checker. Point to drug checking.
- **Later, separate decisions:** letting the owner of a larger server choose who
  can send; importing public drug-checking or public-health alerts, which would
  be the app's first internet fetch (off by default, the whole feed fetched with
  no query, so it never leaks what anyone takes).

### Joining a server: Tailscale (in-app steps shipped on this branch)

Each person joins with **their own Tailscale account**, and the owner uses
Tailscale's sharing to share only the Field Notes device with them. Signing a
friend in to the owner's account would give them every device on the owner's
tailnet and the owner's Tailscale admin page. A shared device is visible only to
that person and quarantined (it can't open connections into their tailnet), and
it's reached by its full `*.ts.net` name, which is the address Field Notes
already pairs with.

- **Done:** Settings → People & devices → Add a person walks through this for
  someone's first device (v0.45.0): their own account, Share from the Machines page
  (with a button to it, naming this computer's tailnet name), accept the invite,
  then scan. Their own phone says, before they choose a
  password, that they're trusting the owner with the computer their journal
  lives on, and that being removed deletes it.
- **To verify by hand before release** (CI can't sign in to Tailscale): with a
  second account, share the built-in `field-notes` device, accept, and pair a
  phone over cellular. The built-in Tailscale answers with `ListenTLS` on its
  own tailnet address, so a sharee's connection should arrive like any other,
  but this hasn't been tested. Also check the Tailscale-app path.
- **Not to do:** sharing devices back to the owner. It isn't needed, and
  Tailscale has been reported to stop resolving shared devices by name when two
  people share both ways.
- **Next:** the phone's "can't reach the computer" help should add "accept the
  share invite, signed in as yourself" for people other than the owner.

**What to tell people (README, "Sharing a server with other people"):** the
owner must be trusted (they run the computer, and removing someone deletes their
journal); use a long password; leave "keep my journal unlocked on this server"
off unless the server must unlock itself; download a backup now and then; lock
your phone's screen, since it holds a key; and agree as a group, up front, on who
runs the server, what they can and can't see, and what happens when someone
leaves.

### Larger groups (design notes, nothing to build yet)

A community server changes the threat model: the owner's trust doesn't scale,
the operator holds many people's records and the legal exposure that goes with
them, and leaders or facilitators have power over members.

- **No role ever reads a member's journal or stats.** Not an admin, not a
  facilitator. This stays true whatever else is added.
- **The membership list is sensitive in itself.** Today the people on a server
  can learn each other's names through tagging; at a larger size, names should
  be visible only to people who have allowed each other.
- **Device sharing scales better than seats:** each member keeps their own
  Tailscale account and sees only the one device.
- A short **group agreement template** (in the repo, not the app) would help an
  operator set expectations before anyone joins.

---

## Shipped in v0.48.0: doses not felt yet (owner's request, 2027-01-01)

- A dose is on the arcs chart as soon as it's logged, dotted, and listed under
  **Soon to be active** (`soonDoses` in arcs.ts). A redose is dotted on top of
  the line for the doses already counting.
- **It turns solid at the reference's fastest onset** (owner's decision), not at
  the peak: the app shouldn't say "soon" about something that may already be felt.

---

## Shipped in v0.47.1: ending a live report, leaving red mode (owner's request, 2026-12-29)

- **End trip report** sits at the bottom of a live report wherever it's shown:
  the phone's Today card and the report's own page, and the computer's live
  screen. The phone opens the end sheet; the computer asks once.
- **Turn off red** is on every page of the phone while the red screen is on.
  Ending a report leaves red on, so the screen doesn't go bright in a dark room.

---

## Shipped in v0.47.0: a forgotten password (owner's request, 2026-12-28)

For people whose journal is on someone else's server (people.rs, rule 8).

- **Recovery code:** 100 random bits, shown once. `recovery.json` holds the
  password sealed under it, never the code. Using it needs a new password and
  replaces the code; changing the password also replaces it. Wrong codes count
  towards the same wait as wrong passwords.
- **Offered** when a journal is created, on Today to anyone without one, and in
  their settings.
- **Start over,** by the owner at the computer only (`person_start_over`, not on
  the portal): moves the locked journal to `people/<id>/set-aside-<time>/` and
  leaves their devices paired. Refused while the journal is open. Not offered from
  a phone, so someone holding a stray link can't displace a journal.
- **The locked screen names the person,** because a pairing link opens its
  person's journal on whatever device opens it, and the screen gave no clue.
- **Not done:** pairing links are still reusable until un-paired, putting a
  set-aside journal back from inside the app, and a recovery code for the owner's
  own encrypted journal.

---

## Shipped in v0.46.0: Insights at the top of Stats (owner's request, 2026-12-20)

A plain-language card, "The last four weeks", above Trends in Stats' All view,
on both pages (`Insights.svelte`, `$lib/insights.ts`, `insights.rs`).

- **Numbers only, by design.** The owner asked for the kind of reading a person
  gets from going over their journal with someone. Reading write-ups would
  break the README's promise that writing is never scanned, and the local AI
  went in v0.42.0, so the card reads doses, times and drug classes only.
  Anything about what someone wrote stays with them.
- **Always the last 28 days**, against the 28 before, whatever range Stats
  shows (it reads the year's data the microdose row already loads). A day runs
  from 4am. Fewer than 3 days with anything logged: "not enough to say much".
- **Routine and as-needed doses count here**, unlike Trends: the everyday
  picture is the point, and a sleeping pill most nights is part of it.
- **What it says:**
  - Days logged out of 28.
  - Days with each drug class. A class has moved under Trends' drug-class rule
    (bigger period at least 3, 1.5 times the other, `splitP` under 0.1).
  - **Up by day, down by night:** days with a stimulant from 4am to 4pm and a
    sedative, drink or opioid from 6pm to 4am, shown from 3 days. Caffeine,
    coffee, tea and nicotine don't count as the stimulant.
  - **Experiences and everything else:** days with a psychedelic, entactogen
    or dissociative not marked routine or as needed, against days with only
    other things.
  - **Taken close enough to overlap** (`insights::overlaps`, on
    `UsageStats.overlaps`): every pair of doses of two substances within 36
    hours, wherever they were logged, through `db::timed_warnings`, the timed
    check an entry uses. Danger and caution are kept, grouped by pair and
    counted in days. An entry's own warnings never compared doses across
    entries, so a G dose and a drink logged separately were never checked.
    Hidden in discreet mode.
  - **Worth knowing about:** substances with a `patterns.rs` note now, as
    chips that open their page. Hidden in discreet mode.
- **Descriptive, like the rest of Stats:** no scores, no good or bad colour, no
  alert. Severity reads as the checker's own words ("Higher risk", "Use care").
- **Found while building it (not fixed here):** the class backstop has no rule
  for two plain depressants, and the bundled DoseWiki lists no interactions for
  GHB, 1,4-butanediol or alcohol. So GHB or 1,4-BD with alcohol, or with a
  Z-drug, gets no warning anywhere: when logging, in Check, or on this card.

---

## Shipped in v0.41.0: journal search on the desktop (owner's request, 2026-12-14)

- **Search above the journal list**, by title, write-up or substance. The phone
  had it already; both now share `journalsearch.ts`. Not covered yet: street
  names ("molly" doesn't find MDMA), timeline moments, intention and setting.
- **Active arcs:** touch a dose tick to read its exact time.
- **Ollama on Macs without Homebrew:** its own app, installed only if it's
  notarised and signed by Ollama's Developer ID.
- **The macOS app is ad-hoc signed,** so Gatekeeper offers Open Anyway.

---

## Shipped in v0.40.0: Plan (owner's idea, 2026-12-12)

Lay out an experience before it happens: what, how much, when, why, and where.
Every warning and dose-tier label comes up in advance, while there's still time
to change the plan. The aim is more intentional use: a plan is a decision made
sober, and comparing it with what actually happened afterwards is where the
learning is.

**Decided:**

- **The name is Plan** ("Plan an experience" in full). Plain, like Today, Check
  and Stats, and safe under discreet mode. ("Test pilot" was considered and
  dropped: it reads as experimenting and pushing limits.)
- **Plans are their own section, separate from trip reports** (2026-12-12).
  A plan is not an experience and is never listed in the journal with them.
  A plan doesn't become a trip report (see step 2 below): the two stay
  separate, and a trip report is started the usual way.
- **Each substance shows its dose ranges as soon as it's added** (2026-12-12),
  so the choice of amount is an informed one from the start. Per route, from
  `pw_lookup` (`PwRoa`): threshold, light, common, strong and heavy in the
  reference's units, with onset, peak, total duration and after-effects
  alongside, and the reference's own interactions list for it. Any
  `dose_note` (figures not from DoseWiki) and timings the person entered
  themselves (`mine`) are marked as such. A substance the reference doesn't
  know says so plainly instead of showing nothing.

**Proposed, not yet decided:**

- **Inform, don't prescribe.** The ranges are always there, but the amount field
  starts empty: Plan never pre-fills a tier or suggests a number. Once an amount
  is entered, Plan says where it falls ("a strong dose by the reference"), as
  `ComboTool` does. This keeps the Companion principles' hard boundary (no
  dosing prescriptions, never encourage redosing) true for the whole app.
- **Ranges assume you know what you have.** Next to the ranges, a short line
  that they assume a substance of known identity and strength, with natural
  products shown at a typical potency as Stats already does. This is the
  natural link to the prep list's "tested what you have".
- **Redoses are limits, not a schedule.** Offer "no redose after T+_" and a
  ceiling, rather than slots to fill. The arcs show what a redose would stack
  onto.
- **No "all clear".** A finished plan with no warnings shows no green state, and
  the line that an absent warning doesn't mean a combination is safe stays on
  the screen.
- **Planned doses are never taken doses.** Kept in their own table (or behind a
  flag every query respects, like sitting), so nothing planned reaches Today,
  Stats, the combination checks on real doses, or the Companion's sense of
  what's active.
- **A plan is a record of intent.** Discarding one is one step and leaves
  nothing behind. Plans stay out of Obsidian export and PDFs unless chosen.

**Built from what exists:**

- `check_combo` with timed doses (`commands.rs`) already drops pairs that never
  overlap and softens ones that only meet past a peak: a planned timeline goes
  straight in, with the same answers on the desktop and the phone.
- The arcs chart and tier labels from `ComboTool` / `ActiveArcs`.
- The "may still be active" doses from the last two days join the check, so last
  night's drinks or this morning's stimulant count against the plan.
- Intention and setting are the experience's own fields, prefilled when the plan
  starts.

**Order of work:**

1. **The Plans section and Plan screen.** A list of plans of its own, and a screen
   for one: substances (each showing its ranges when added), amounts, planned
   times (relative to a start time), intention, setting, solo or with a sitter.
   Timed combination check, arcs, tier labels. Save, edit, discard.
   **Shipped in v0.40.0.**
   What was built, and the calls made along the way:
   - **Where it lives.** Desktop: **Plan** in the sidebar, after Check. Phone: a
     third tab in Check (Combination · Look up · Plan), so the bottom bar keeps
     its four places. One component, `src/lib/Plans.svelte`, on both.
   - **Storage** (`src-tauri/src/plans.rs`): a `plans` table, with the planned
     doses as JSON inside the row instead of a table of their own. Nothing that
     reads `doses` can reach them, so "never taken" holds by construction, and a
     test checks it. Commands `list_plans`, `save_plan`, `delete_plan`, exposed
     to the phone and routed for a laptop connected to a server.
   - **Discard leaves nothing in the file:** saves and deletes run with SQLite's
     `secure_delete` on, and a discard checkpoints and truncates the write-ahead
     log. A test looks for a discarded plan's text in the database file and
     finds none. Backups made earlier still hold it; the confirm says so.
   - **Ranges:** per route, threshold to heavy in the reference's units, timings,
     `dose_note`, the person's own timings marked, the reference's interaction
     list behind a tap, shown once per substance. An unknown substance says so.
     Plant material reads as the rest of the app reads it: cactus against
     Mescaline's ranges at a typical potency, truffles on the psilocybin scale.
     The "assumes it's what you think it is" line is under every substance.
   - **Amounts:** the box starts empty. Route and unit fill in from the reference
     (not the amount). The read is a description ("A strong dose by the
     reference."), strong and heavy in the caution colour; a test checks the
     wording never says should, try, aim or take. Another route's ranges are
     never borrowed.
   - **Times:** a start date and time (the next whole hour by default), each dose
     at T−1:00 to T+24:00, shown with its clock time.
   - **The check:** planned doses at their planned times, plus anything logged in
     the 48 hours before the start (the checker drops pairs that never overlap);
     the screen names the journal doses it counted. With no notes it says
     plainly that this isn't the same as safe; with one substance, that there's
     nothing to combine.
   - **Repeat doses are allowed** (a booster is a planned harm-reduction practice
     for some), with the arcs showing the stack and a free-text **Limits** field.
     Revisit if the owner wants redoses framed differently.
   - **Not in this step:** plans aren't copied by "Sync journal to server", and a
     phone or laptop that can't reach its computer says plans need it (no
     outbox: a plan only matters before it happens).
2. **Start from a plan.** First set aside (2026-12-12), then asked for by the
   owner (2026-12-15); **shipped in v0.42.0.** **Start trip report** at the
   bottom of a plan (not shown once it's set beside a report or marked as not
   happened) saves the plan if it has changes, starts a live trip report now
   with the plan's name, intention and setting, and sets the plan beside it
   (the same link "How it went" makes, since starting from it is the person's
   pick). The live view opens with the first planned substance and its amount,
   unit and route filled into the dose form (the quick log on the computer,
   the dose sheet on the phone). It is **filled in, not logged**: a dose is
   logged when it's taken, by the person. Ghost doses on the arcs are still only
   an idea.
   - **The rest of the plan, in the live report** (owner's request, 2026-12-27;
     **v0.45.1**): **Your plan** in the live report (`PlanLive.svelte`) lists
     every planned dose. **I'm taking this now** fills in the dose form; still
     never logged for the person. Which are done is worked out from what's
     logged (`planProgress` in plan.ts), not stored, so Undo opens a step again.
     Times count from the first planned dose as it was really taken. No
     countdown, no alert, and nothing is called late or missed. The person's own
     limits and dose notes show beside it.
   - A report started first can be given a plan: **Use it with the live trip
     report** on the plan. Plans whose report is live are under **Happening now**.
   - Any dose logged while your own report is live says where it's going
     (**Goes in**: the live report, or its own entry), starting on the report
     unless it's from over an hour before it began or the report has been open
     over a day (`livereport.ts`). Never into one you're sitting for.
3. **Plan against what happened.** A factual note in the write-up ("planned one
   redose, took three"; "planned 2 g, took 2 g"). Worded as something to notice,
   never a score, in keeping with Stats' no-streaks rule. A pattern in Stats
   maybe later. **The person picks the trip report (owner's decision,
   2026-12-12)**, never matched by time. **Shipped in v0.40.0:**
   - A saved plan whose start has passed gets **How it went**: the person's own
     trip reports from within two days of the start, nearest first (all of them
     behind "Show all trip reports"), never a note or one kept as a sitter.
     **This was the one** links it; **It didn't happen** says so. Either can be
     changed or unlinked. `link_plan` in `plans.rs`, separate from saving, so
     editing a plan keeps its link. Deleting the trip report unlinks it.
   - Once linked, the plan and what was logged sit side by side (`compare` in
     plan.ts, `PlanCompare.svelte`): per substance, planned and taken (count and
     total, added up only in a shared unit), "not on the plan" and "not taken",
     the span of planned and taken times, the intention, and the limits as the
     person wrote them. No verdict on whether limits were kept, no score; it
     ends "Something to notice, not a score." Street names line up with the
     substance they mean.
   - The trip report shows it too, as **Planned ahead** below its intention and
     setting, on the desktop and the phone (`PlanForEntry.svelte`).
4. **Optional prep list.** Tested what you have, a sitter or Never Use Alone,
   water, a way home, regular medications checked. A reminder, never a gate.
   **Owner approved (2026-12-12); shipped in v0.40.0:**
   **Getting ready** on every plan. Eight items of its own (`PREP` in plan.ts,
   `PREP_KEYS` in plans.rs, kept in step by a test), each with a line of why:
   tested what I have (a test says what, not how strong), regular medications
   (add them to the plan so the check covers them), someone knows where I'll
   be (Never Use Alone's number shows when the plan says "On my own"), who to
   call (Get help, Fireside Project), water and food, a way home that isn't
   driving, time to rest. Plus up to 20 of the person's own. Added 2026-12-15
   (owner's request, shipped in v0.42.0): eat a light meal 2-3 hours before
   dosing. Ticks save with the plan. Nothing waits on them, and there's no count of how many are done.
   Added 2026-12-17 (owner's request, shipped in v0.43.0): **wait to eat until
   two hours after the peak**, the owner's reason being that eating sooner can
   bring on bad indigestion with LSD, for example. It shows only when a planned
   substance is a psychedelic by the reference's classes (`isPsychedelic`,
   `showsPrep` in plan.ts); a tick on it stays saved if it's hidden. Its hint
   points to each substance's Peak timing and says to go by your own needs if
   you have to eat regularly (diabetes, say). "Water and something to eat
   nearby" became **Water nearby, and food for later**, so the two don't
   contradict each other.
5. **Tag who'll be there.** Owner's idea and decisions (2026-12-15),
   **shipped in v0.42.0.**
   - Under **Who'll be there**, unless the plan says "On my own", the person can
     tag someone who shares the server. The list is the one dose tagging uses:
     only people the two of them have each let the other tag (tagging.rs).
     Their server id and the name they went by are saved in the plan (`people`
     in plans.rs), and the plan list shows "With Sam".
   - **They get the whole plan** (owner's decision, 2026-12-15: "it seems more
     consensual that way"). Name, time, intention, setting, who'll be there,
     every planned dose with amount, timing and note, limits, and what's
     ticked on the prep list, so the person tagged knows what they'd be
     agreeing to before they say yes. Only who else is tagged (each person sees
     only that they were) and how it went stay behind (`plans::shared`). This
     replaces a briefly built choice of heads-up or copy, and is a deliberate
     exception, for plans only, to the 2026-12-09 rule that amounts are left
     out of what's shared by default: a dose tag is one number that could
     anchor someone's own dose; a plan is an invitation, and consent needs the
     whole of it.
   - Sent when the plan is saved, to people newly tagged. Saving again gives a
     tag still waiting the new version, never a second one. Untagging someone,
     or discarding the plan, takes back a tag they haven't answered. One they
     added is theirs to keep. A decline shows as "declined", with **Tag again**.
   - The person tagged sees it on Today (phone) or the Journal (computer), and
     in Plan, with **Add to my plans** or **Decline**. Adding saves a plan of
     their own with the same time, place, doses (amounts included) and limits,
     the sender named under Who'll be there (and not sent it back). Their
     intention and prep list start blank: the sender's were shown on the card,
     but they're the sender's.
   - Same rules as dose tags: a pending plan tag is only in memory on the
     server, and the sender learns accepted or declined, nothing more.
6. **Save a plan as a PDF.** Owner's request (2026-12-17), ✅ shipped in v0.43.0.
   **Save as PDF…** beside Save plan, on the desktop (a save dialog) and the
   phone (Share, or Download where there's no share sheet). `planPdf` in
   pdf.ts, built on the trip report's PDF code: one US Letter page for a
   typical plan, with the name and start, set and setting with who'll be there,
   every planned dose at its clock time and T+ with where the amount falls,
   the combination notes as the screen shows them, limits, and Getting ready
   with ticked and empty boxes drawn (labels only: the hints point at the
   screen). It's the plan as it is on screen, saved or not. Name, time and
   doses are always in; set and setting, combination notes, limits and
   Getting ready can each be left out. Real names, even in discreet mode, said
   on the screen as for trip reports. A plan goes into a PDF only when the
   person saves one.
7. **Arcs in the PDFs.** Owner's request (2026-12-18), ✅ shipped in v0.44.0. A trip
   report's PDF and a plan's can carry the arcs chart, ticked by default and
   offered only when there are doses to draw ("Arcs: each substance's likely
   effect over time"; on a plan, "How it would likely overlap"). The chart's
   layout moved out of ActiveArcs.svelte into arcchart.ts, unchanged, so the
   screen and the PDF draw from one place and can't drift. pdf.ts draws it in
   lines (no picture, nothing embedded) at the desktop chart's size, scaled to
   the page, with the tier grid, the key and the screen's own fine print. A
   trip report's chart comes first, as on the screen, with its moments on it
   only when moments are ticked; a plan's goes after the doses. A live trip
   report's PDF draws what the screen does: what's active, with "now". Only
   the entry's own doses, never other entries' still-active ones. The pages
   look the reference up when the PDF choices open, so the phone's share
   sheet still opens straight from the tap.

**Open questions:**

- Tolerance from recent use (psychedelic cross-tolerance, say) would be useful,
  but the reference holds tolerance only as prose. Worth a structured field, or
  leave it to the reference text?

---

## Shipped so far (v0.3.1 — DoseWiki, encryption, Obsidian & tool-enabled Companion)

> v0.3.1 follow-ups on top of the v0.3.0 batch: in-app **model management**
> (switch/download models any time), **encrypted backups** even for a plaintext
> journal, an **Obsidian "sync at your own risk"** notice (exported notes are
> plaintext outside the app's encryption), **erase-all-data & uninstall** helpers,
> "password" wording, and a **Settings** tab (formerly "Data & security").

- **Journal** — experiences, doses, and a live timeline in a local **SQLite** DB
  (`db.rs`), with **edit/delete** everywhere and **backdating** (log past
  experiences at their real time).
- **Local Companion** (`ollama.rs`) — a calm, non-judgmental harm-reduction chat
  that talks **only** to a model on your machine via Ollama (`127.0.0.1`, nothing
  leaves the device). It's *session-aware*: it reads a read-only summary of the
  current experience's doses and interaction flags (opt-in "share session").
- **Text import** — paste a past experience in plain words; the local model
  extracts substances, doses, and timeline into a **review-before-save** preview.
- **Dose reference** (`pw.rs`) — a **bundled, fully-offline** reference of dose
  ranges, durations (onset/come-up/peak/offset/after-effects/total + half-life),
  routes, and **graded** interactions. Sourced from **DoseWiki** (**577 substances,
  CC0 public domain**), slimmed to ~0.9 MB (`data/dosewiki/slim.py`) and shipped as a
  Tauri resource loaded into the cache on launch — **no network call at all**. A
  courtesy DoseWiki credit is shown in-app. *(Migrated off PsychonautWiki's live
  CC-BY-SA GraphQL scrape — shipped in v0.3.0.)*
- **Encryption at rest + backup/restore** (`crisis.rs` aside, in `db.rs`/`commands.rs`) —
  opt-in **SQLCipher** passphrase encryption (AES-256); the app opens to an **unlock
  screen** when the journal is encrypted. Enable/disable/change-passphrase and
  single-file **VACUUM INTO backups** + restore, all in a **Settings** tab.
  The startup disclaimer can be dismissed ("don't show again"). *(v0.3.0.)*
- **Obsidian vault sync** (`obsidian.rs`) — **bidirectional, fully offline**. Export
  each experience as a readable Markdown note (frontmatter + doses/timeline) with a
  canonical ```fieldnotes``` block for lossless round-trips; import reads that block
  back (vault wins on conflicts), leaving hand-written notes untouched. *(v0.3.0.)*
- **Tool-enabled Companion + live session + crisis guardrails** — the Companion can
  now **act** via tools (log doses/notes, session status, dose/interaction lookups)
  at the user's request; a calm **live-session** workspace (elapsed time, running
  timeline, one-tap logging, panic button) supports altered states; and a
  **deterministic crisis layer** (`crisis.rs`) surfaces graded, localized emergency
  resources **independent of the model**. System prompt follows the Zendo four
  principles + Fireside stance with consent-based support-style intake. *(v0.3.0.)*
- **Deterministic safety checker** (`interactions.rs`) — flags dangerous combos,
  wired to the dose-reference interaction data; DoseWiki's dangerous/unsafe/caution
  tiers map onto our danger/caution/note severities (with the reason text), and
  inline dose-range + interaction warnings appear while logging a dose.
  *v0.21.6:* pairs only count when both doses were active at once
  (`session_warnings`, by DoseWiki total duration per route); warnings render as
  tappable `RiskNotes` with harm-reduction `advice` per class pair; wildcard
  families (`5-MeO-xxT`, `2C-x`) match by pattern; 1,4-B inherits GHB's
  warnings; `SEVERITY_OVERRIDES` (MDMA + mephedrone → caution). The crisis
  layer now reads only what's written: a logged combination never raises it.
- **Distribution** — cross-platform installers (macOS universal `.dmg` +
  Linux `.AppImage`/`.deb`/`.rpm` + **Windows NSIS `.exe`/`.msi` from v0.5.0**)
  via `tauri-action` CI on `v*` tags, plus **in-app auto-update** (Tauri updater;
  "Install & restart" banner). macOS is currently **unsigned** (right-click →
  Open on first launch) pending an Apple Developer ID; Windows is unsigned too
  (SmartScreen "More info → Run anyway").

---

## Shipped in v0.4.0 / v0.4.1

### Offline knowledge corpus — DoseWiki prose, BM25, no embedding model

`data/dosewiki/corpus.py` → `src-tauri/resources/dosewiki-corpus.json`
(**7,823 chunks / 575 substances / 3.6 MB**), searched in-process by
`knowledge.rs`. Reachable three ways: the Companion's `search_knowledge` tool, the
`knowledge_search` command, and a **Search the reference** card in the Substances
tab. The index is held in `Knowledge` state **independent of `Db`**, so it works
while the journal is locked — it's public CC0 data, not user data.

Search returns *excerpts*, which is the wrong unit when you want to understand a
substance rather than answer one question. So the same corpus is also readable
**whole**: `knowledge_entry(slug)` returns every passage of one substance in
corpus order, `knowledge_entries()` lists all 575 alphabetically for browsing
without a query, and the Substances tab pairs the opened entry with its
`pw_lookup` dose panel. The panel and the prose stay visually separate on
purpose — rule 1 below still holds, the prose never supplies a number.

The rules below are **load-bearing**. They are why this is safe to ship; read
them before touching any of it.

### Upstream contribution drafts (`contribute.rs`)

A user-added substance DoseWiki doesn't cover becomes a **DoseWiki-shaped JSON
draft** the user reads, saves to a file, and submits **by hand**. Three
non-negotiables, each with a test:
- **No network. Ever.** There is no HTTP client in `contribute.rs` and there must
  never be one — not even an opt-in auto-upload. The data is legally fraught and
  it is not ours to send.
- **No journal data in a draft.** Built from the *catalogue* row only — never a
  dose, an experience, or a timestamp (including `created_at`: when you first
  catalogued a compound is itself a disclosure). `draft_carries_no_journal_data`
  enforces it.
- **No invented numbers.** Dose/duration blocks ship **empty**. Parsing the user's
  free-text dose note into structured ranges would mean guessing at figures and
  sending the guess upstream with authority it hasn't earned.

### Reference suggestions (`suggest.rs`)

Timings a person typed in themselves (`my_refs`) and catalogued substances the
reference lacks can be suggested back to **this repo**, as a prefilled GitHub
issue (template `.github/ISSUE_TEMPLATE/reference-data.md`, label
`reference-data`) that the person opens in their own browser and submits, or
doesn't. The same three non-negotiables, each with a test:
- **No network. Ever.** `suggest.rs` returns URLs; it has no HTTP client and
  must never get one. "Submit anonymously from the server" was considered
  (2026-10-16) and turned down: a token shipped in the app would be extracted
  and abused, and a relay would see each sender's IP next to the substance they
  asked about, which is exactly the lookup leak the privacy rules forbid. The
  cost is that submitting needs a GitHub account (any, including a new one).
- **No journal data.** `my_refs` name and data, and the catalogue row, only.
  Never `updated_at` or `created_at`. `issues_carry_no_journal_data`.
- **No invented numbers.** Timings go out in the person's words; a dose note as
  prose. Each issue says it is one person's report, not a source. Nothing goes
  into the bundled reference (`ROUTE_OVERRIDES` and friends) until it has been
  reviewed by hand, ideally with more than one report or a citable source.

**Issue #23, the first batch (decided by the owner 2026-10-23).** Erowid's pages
couldn't be fetched to check, so the drug label and a human PK study were used.
Zolpidem: the owner's oral timings in full; they fit the label's PK, and the
note carries the label's next-morning warning. Kratom: the come-up set to reach
mitragynine's measured peak (Huestis et al. 2024, 1–1.3 h), less DoseWiki's
onset; no peak length or wearing-off, since nothing gives them. 1,4-Butanediol:
the owner's onset-to-wearing-off, with DoseWiki's longer total and after-effects
kept so the line doesn't invite an early redose. Ketamine IM: no change, the
suggestion sits inside Erowid's figures already there. SR-17018: already added
(`00bea61`). Nurtec: declined, not psychoactive; it stays the owner's own.

**Issues #32 and #33, the second batch (decided by the owner 2026-10-28).** Most
of both repeated #23 word for word: its "shared" marks had never reached the
computer from the phone (fixed in v0.34.5), so the app offered them again. The
three new items: San Pedro powder is Mescaline, so the cactus names now match it,
its total is Klaiber et al. 2024's 6.4–14 h (100–800 mg, longer at higher doses),
and it has the owner's come-up and wearing-off. Syrian rue: added with no dose
figures and the owner's timings, sharing Ayahuasca's interactions (the same
harmala MAOIs); no human timing or dose study was found. Ondansetron: not added,
not psychoactive, but classed QT-prolonging so it's flagged with ibogaine (FDA
label); its label's serotonin-syndrome reports aren't flagged, by the owner's
choice, so it isn't "danger" with the ayahuasca it's often taken for.

**San Pedro and peyote are cactus, not mescaline (owner's report, 2026-11-13; v0.35.0).**
As aliases of Mescaline (ours from #32, and DoseWiki's own Peyote, San Pedro,
Cactus and Buttons), 1500 mg of San Pedro powder was saved as 1500 mg of
mescaline and drawn as a heavy dose. They're their own entries now, by weight of
cactus, sharing Mescaline's interactions and timings, with no dose figures:
mescaline content runs from 0.05% to 4.7% across San Pedro-type cacti
(Ogunbodede et al. 2010), and DoseWiki's own note says its figures are for the
pure HCl. Doses already saved as Mescaline stay as they are; edit the name to
San Pedro to move one. v0.35.1 (owner's choice, 2026-11-13): a cactus dose can
carry the person's own estimate of its mescaline (mg, or worked out from the
batch's %), saved as the dose's estimate in "mg mescaline". Only that estimate
is tiered, against Mescaline's ranges, and shown as "about"; Stats charts it on
its own "mg mescaline" axis. The weight of cactus is still never compared.

Each item is shared (never asked about again; if edited, listed in Settings as
changed but not counted by the reminder, since v0.33.1; tracked in
`ref_suggestions` by the person's own words, so a reference update isn't a
change, since v0.34.5) or kept private (never offered again). The reminder on
Today, phone and desktop, asks at most once every 30 days and only with
something pending; never during a live trip report, with names hidden, or on a
desktop connected to a server. "Not now" counts as asked; "Don't ask me again"
turns it off, and the list stays in Settings either way.

---

## Shipped in v0.6.0

- **Edit timeline notes** — in-session timeline entries could only be added or
  deleted; now they can be edited end-to-end (`update_timeline_event`:
  `TimelineUpdate` + db fn/test in `db.rs`, command in `commands.rs`, registered
  in `lib.rs`, portal allowlist + dispatch in `portal.rs`, `updateTimelineEvent`
  in `src/lib/api.ts`). Desktop: ✎ on each timeline entry opens inline edit
  (note, mood, intensity, time). Phone: tap a timeline note to edit note +
  intensity, with delete in the panel.
- **Bug fix: phone portal showed times in UTC** — `hhmm`/`day` in
  `src/routes/m/+page.svelte` sliced raw UTC ISO strings, so times were off by
  the timezone offset and evening sessions showed the wrong date. Now converted
  to local time; stored data was always correct, no migration needed.

---

## Shipped in v0.39.0: sleep by substance, the sitter note, named combos

- **Sleep by substance** (follows item 6 of the Stats plan, the morning sleep
  check-in). `stats::sleepBySubstance` compares each substance's rated nights
  with the rest, a dose counting for a night if it fell in the 24 hours before
  that night's bedtime; three nights each way, means and counts only, framed as
  associational with the indication-bias caveat. Shown as a diverging bar chart
  (`UsageStats.svelte`), polarity carried by direction, sign and label as well
  as colour. Routine and as-needed substances are included (coffee and sleep
  aids are the point). Replaces the near-bedtime frequency list; the pooled
  late-dose summary still uses the on-board-at-bedtime window. The morning
  question's on/off is a button.
- **The sitter note and one-tap moments** (`$lib/sitting.ts`, both pages). Shown
  once per device on the first live sit (`fieldnotes.sitterNoteSeen`), then under
  Sitting tips. Mark moment saves a wordless moment ("Marked · add words";
  "Moment marked" in a PDF). Starting or ticking a sit asks to keep names and
  initials out.
- **Named combinations** (`core::combos`, `list_combos` on the command, portal
  and wasm): the Borax combo (Blue Bliss, Pink Star) expands to its parts in
  `combo_warnings`, with provenance and a peak-synergy note, and a recipe tool
  plots each part against its dose tiers. Methamphetamine isn't offered as a
  substitute.
- **People: share the computer, not the account.** Pairing someone's first
  device shows the Tailscale share steps (their own account; Share this machine
  from the Machines page). README: "Sharing a server with other people".

---

## Shipped in v0.35.4: updating mid-sit

- **A phone may update the server during its own live trip report** (owner's
  request, 2026-11-24). `server_update::blocked_reason` no longer blocks on the
  asker's own open session: the session survives a restart, and the phone
  waits, reconnects and keeps new entries in its outbox. `live_note` tells the
  phone what happens, shown in the confirm step. Someone else's recently active
  session still blocks, with no override; for anyone but the owner, the owner's
  open session is someone else's. Needs the server on v0.35.4.
- **The laptop says what an update restart does to a live trip report**
  (`updateLiveNote`, Restart now / Not now, in the banner and Settings), and
  reopens that report's live view once the app is back
  (`fieldnotes.resumeLiveAfterUpdate`, used once). The live view covers the
  banner, so it's keyed on the report going, not on the view being open; one
  started over a day ago doesn't count.
- **CI: release caches kept warm on main** (`warm-cache.yml`). Tag builds can
  only restore caches from their own tag or main, so every release had compiled
  from scratch; Release now restores main's and saves none.

---

## Shipped in v0.35.3: the chart first

- **Every trip report leads with its chart** (owner's request, 2026-11-24, for
  sitting with clients). Phone (`m/+page.svelte`, the open entry): the arcs sit
  above the timeline, live (your own: `arcDosesFor`, as on Today; a sit: theirs
  alone) and finished (`past`). Not while building a past session. Desktop
  (`+page.svelte`, the entry card): above the intention, setting and write-up.
- **Moment dots read their height off the drawn line** (`ActiveArcs.svelte`,
  each line's `path`), not the dose model, which differs from the drawn line at
  the softened knees, the after-effects tail and a block's flat top.
- **A fast come-up leaves the baseline at the dose.** The knee-softening blur
  narrows within three blurs of a dose taken from rest, both ways, so it can't
  lift the line's first point (vaped cannabis started mid-air) or raise the
  baseline before a dose.
- **Live sit note in the present tense**: "You're sitting for someone" until it
  ends.

---

## Shipped in v0.35.2: everyone names themselves

- **Anyone on a server chooses the name others see them by** (owner's request,
  2026-11-15). Until now only the owner could; everyone else kept the name the
  owner typed when adding them. `tag_set_my_name` (`portal::set_my_name`)
  renames whoever the device belongs to: the owner's name in `tagging.rs`,
  anyone else's in `people.rs` (`People::rename`). It never takes a person from
  the request, and refuses a blank name or one someone else here already goes
  by (any case). On the phone the field shows for everyone; a laptop connected
  to a server routes it there (`remote::ROUTED`) and renames its own person.
  `tag_set_owner_name` stays, owner-only, for older phones.

---

## Shipped in v0.34.0: tagging from Edit dose, and on the computer

- **Tag someone in a dose already logged** (owner's request, 2026-10-17). Edit
  dose on the phone and the computer (`DoseTagPicker.svelte`): picking someone
  only marks them, and the dose goes when it's saved, edits included
  (`sendOnSave` in `tagging.ts`). Each sent tag remembers its dose
  (`dose_id`, still only in memory), so a dose shows who was tagged and what
  they did with it; sending again refreshes a tag still waiting, skips one
  accepted, and sends anew after a decline (`tagging.rs`). The phone's receipt
  reads the same record instead of keeping its own.
- **Tagging on the computer.** The server computer tags as its owner
  (`tag_*` commands in `commands.rs`, the portal's names); a connected one
  routes them to its server (`remote::ROUTED`), as the person it was paired
  for. Settings → Devices & sync → Tagging; tags waiting show at the top of the
  journal and open the quick log filled in, answered once it's logged.
  Tagging right after logging stays phone-only.

## Shipped in v0.33.0: the dose reference, and substances it doesn't know

- **The Field Notes dose reference** (`pw.rs`): DoseWiki with structural fixes
  on load, Erowid figures, pure psilocybin. See "Dose reference review" in this
  file and `data/dosewiki/REVISIONS.txt`.
- **Asked on the dose receipt** (`unknowns.rs`, `SubstanceQuestion.svelte`,
  owner's request, 2026-10-16). After a dose of something Stats can't place in
  a drug class (`families_of` gives only "other"), or with no timings from the
  reference or the person: what kind of drug, and how long it lasts. A class is
  saved as the catalogue entry's classes, changing nothing else on it; timings
  as the person's own (`my_refs`). Asked once per substance, answered or
  skipped (`substance_asked`). Most substances arrive by being logged, which is
  why it's here and not only in the catalogue form.
- **Class and timings in the catalogue form** (`ClassPicker.svelte`), phone and
  computer: drug classes by their everyday names, the combination-only classes
  (MAOI, SSRI, lithium...) one tap away; then the timings form when the
  reference has none.
- **SR-17018** (`EXTRA_SUBSTANCES`): an opioid, owner's oral timings, no dose
  figures. An extra substance can now give its own classes when there's no
  entry to share them with; a route with timings and no figures has no unit.
  The built-in matcher classes it as an opioid too.
- **Suggesting reference data** (`suggest.rs`): see "Reference suggestions"
  above.
- **Fix:** a block's height counts only doses still felt (`arcs.ts`
  `amountAt`), from 2026-10-09, merged here.

---

## Shipped in v0.32.0: drug classes in Trends (owner's request, 2026-10-16)

- **Drug-class card** (`Trends.svelte`, `familyMix` in `stats.ts`). Which drug
  classes recent experiences had in them and which moved. Counted per
  experience, not per dose, so redosing doesn't read as more often (the
  redosing card covers that). A class moves only when the bigger period has at
  least 3, one period has 1.5 times the other, and a two-sided exact test on
  the two counts (`splitP`, periods of equal length) is under 0.1, the same
  cut-off Trends' Fisher tests use. Too few to tell isn't shown.
- **Steady rhythms** (`rhythm`, `rhythmWord`). For a class that hasn't clearly
  moved, a regular rhythm over the last year (or both periods, if longer):
  at least 4 occasions (doses within 2 days are one), a typical gap of 6 to 120
  days, three in four gaps within half to double it, the last within two gaps
  of now. Once a month is a pattern even when the 30-day view has 1 against 1.
- **Routine doses are no part of Trends** (owner's decision, 2026-10-16). Before,
  a routine substance kept its amount and redosing trends and counted as a
  second substance in combinations. The dose chart and the rest of Stats still
  count them, so a habit filed as routine by mistake stays visible there.
- **"Drug class"** replaces "family" in what people read. Code names keep
  `families`.
- **Sedatives, and alcohol on its own** (owner's decisions, 2026-11-25;
  released in v0.36.0). The `depressants` class reads "Sedatives": in a
  mental-health journal "depressants" is easily taken as being about depression.
  The key stays `depressants`, and combination warnings and the class picker
  still say "depressant", where slowed breathing is the point. Alcohol is its
  own class (`alcohol`, after Sedatives): DSM-5 keeps it apart from the
  sedative-hypnotics, and with most people drinking, a shared class let steady
  drinking hide a change in benzo or sleeping-pill use. A drink by name
  (`stats::is_drink`) is alcohol whichever source called it a depressant.
- **A routine substance picked on its own gets its own trends** (owner's
  decision, 2026-11-25; released in v0.36.0). Still out of the overall
  Trends, but picked alone it shows, when either clearly moves: **amount per
  day** (every dose in a day added up, the median changing by a quarter, at
  least 5 days in each period) and, for a stimulant, **time of day** (the
  median time of the day's last dose moving by 2 hours or more; a day runs from
  4am). With a bedtime and a half-life, the time card adds how many days ended
  within the half-life's low end of bedtime, as the time-of-day chart counts
  it. These are the stimulant signals in the patterns table; a steady
  prescription stays quiet.
- **As-needed-only entries aren't experiences in the drug-class card** (fixed
  2026-11-25, released in v0.36.0). "How often" already left them out, but the drug-class card and
  its rhythms counted a zolpidem-only night as a sedative experience. An
  as-needed dose alongside something else still counts toward its class.

---

## Shipped in v0.29.0 — active arcs

- **Active arcs** (`arcs.ts`, `ActiveArcs.svelte`, desktop live view and the phone's
  live card). One line per substance, every dose summed into it (by the reference's
  unit through `measure`/`inUnit`; a dose that can't be compared leaves the line
  untiered and dashed, never guessed). Shape from DoseWiki stages: rising over the
  come-up, whole through the peak, falling over the offset; after-effects are a
  separate dotted tail, not dose. Height is the combined amount through the bottom
  of each tier (threshold, light, common, strong, heavy). Fastest-to-slowest timing
  band shows only for the line tapped in the key. Phases, not countdowns; no "clear
  by" time. Combinations stay in RiskNotes, off the chart.
- **Where it shows.** Doses come from every entry live or started/ended in the last
  48 h (`recentEntries`, `recentDoses`), not just the live one. Phone: the live
  card (rows, chart behind "Show chart", remembered per device); Today without a
  live trip report (only while something is active); Check (rows only, "Check
  what's still active" fills the combination field). Desktop: the live view; the
  Journal tab with nothing open; the Check tab. Both: finished trip reports get the
  chart read-only (`past`), moments on it. Deliberately not a bottom-bar slot: the
  last slot is Talk by default, and mid-session is when the Companion matters.
- **v0.29.2: active means felt, now.** `isActive`: a dose before its slowest
  offset ends (after-effects don't count), drinks while any are being processed,
  no timings for `UNKNOWN_ACTIVE_HOURS` (8, the combination check's figure). Only
  active lines are drawn or listed, on `nowWindow` (earliest dose still counting,
  at most 12 h back, to 30 min past the slowest felt end), and amounts, tier and
  phase count only those doses. Nothing draws until every lookup has answered.
- **Redose classes** (`redoseOf`): additive (depressants, opioids, GABAergics,
  dissociatives, the GHB family, drinks, smoked cannabis), blunted (entactogens,
  stimulants), partial (psychedelics), delayed (eaten cannabis). The line always
  shows the combined dose; the class only sets what the row and key say.
- **Drinks** (unit `drink`, any name) are one series on their own 0–8 drinks scale,
  never compared with DoseWiki's alcohol ranges (they mix UK units and drinks).
  Cleared at `DRINKS_PER_HOUR` = 1, owner-approved 2026-10-08 over the slower
  forensic average (~0.015 g/100 mL/h, about half a US drink an hour at 70 kg); the
  key says so.

## Shipped in v0.13.0 — phone redesign + paste a trip log

**Phone redesign** (`src/routes/m/+page.svelte`, rewritten) from a three-lens UX
review run 2026-09-26: task flows/IA, impaired-state accessibility, and reading/
editing. Decisions:
- **IA:** Today · Journal · ＋ · Check · Talk. ＋ opens a "New" sheet (dose, live
  session, past session, paste a log, journal note). Combo + Look up merged as Check.
- **Vocabulary, one word per thing:** entry / session / journal note / moment /
  write-up. ("Note" used to mean three things.)
  **v0.21.4:** a session in progress is called a **live trip report** in the UI
  (was "live session"); a finished one is still a session. Today keeps one
  "+ Log a dose" button; the other "new" actions live only under ＋, now
  labelled "＋ New", which also offers "Add a moment" during a live trip report.
- **Bottom sheets for every edit** (they open at the thumb; editors used to render
  below the whole timeline, off-screen). Entry actions in a sticky bar.
- **Deferred delete + Undo (8s)** instead of `confirm()`; Delete separated from Save,
  entry delete is two deliberate taps.
- **Every dose goes through `quickLog`**, so doses into existing entries get the
  12-hour wider check and `stretchToCover` too. After a dose, `crisisScan("", id)`
  runs as on the desktop — combinations only; **journal text is still never
  scanned** (crisis policy unchanged).
- **Help button on every screen**, `emergency_resources` cached in localStorage for
  when the server is unreachable. `telOf()` dials the first phone number in a
  contact, not every digit in it (the old `replace(/[^\d+]/g,"")` produced 911112).
- **Data integrity:** `num()` accepts comma decimals and refuses NaN (was silently
  saved as null); blank times are refused rather than becoming "now"; `portal.ts`
  times out after 20s with "may or may not have saved" wording (no blind retry).
- Tokens with a light scheme, safe-area insets, ≥44px targets, visible labels,
  `aria-live` toasts, `aria-pressed`/`aria-current`, reduced-motion.
- `allWarnings` dedup is now order-insensitive per pair (desktop benefits too).

**Paste a trip log** (`src/lib/tripimport.ts` + `src/lib/TripImport.svelte`, on
both screens). **Deterministic** — no model — so it works on the phone and every
line is shown before saving. Clock times (am/pm, 24h, bracketed), T+/`+1h30`/`90
min in` offsets, midnight rollover, continuation lines, `n/10` intensity. Doses are
an amount+unit plus a name; names resolve against the user's catalogue then the
dose reference's 577 names and street names via the new read-only `pw_names`
command (portal-allowlisted; reference data only). A unique *main*-name prefix
wins before street names ("mesc" → Mescaline, not TMA's "Mescalamphetamine");
street names that are ordinary words ("pot", "beans", "tabs") never match
mid-sentence. `saveTripLog` (quicklog.ts) creates an ended session and runs the
wider check per dose.

v0.20.1: percent-encoding is decoded a word at a time (a log with one encoded
paragraph pasted in); a date-only line before the first timed line
(`Date: 02-28-2026 12:30pm`) dates the log, with day/month order from the locale
when ambiguous; and the first line under a bare time (`12:30pm` on its own) is
read as that line, so a dose there is a dose.

v0.21.5: 12-hour logs with no am/pm roll half a day, not a day, and the preview
asks am or pm (guessed from a time on the date line; an am/pm further down
settles it). `+` and comma lists split into a dose per item when every item reads
as a substance and one is anchored (an amount, or a whole catalogue name). Doses
are tagged with whose they were (`- Name`, `(11 A 6 B)`, then `Name 40mg`); the
preview asks which is you and saves the rest as notes. Untimed paragraphs after
the last timed line and a blank line become the write-up. Route words stay out
of names; an unwritten route comes from the same substance earlier in the log,
then quick log's remembered shape, then `RARELY_ORAL` (DMT/5-MeO-DMT vaporized
unless an MAOI is mentioned, ketamine insufflated). `EXTRA_ALIASES` in `pw.rs`
adds names DoseWiki lacks (4mmc, 14b, dexamp…) on load, surviving a refresh.

**Dev harness:** `cargo test --lib portal::tests::dev_portal -- --ignored
--nocapture` serves a real portal on a seeded throwaway journal (with the real dose
reference) for driving the phone UI in a browser.

## Shipped in v0.12.0 — one computer as the server

**The ask:** a Mac mini that's always on runs the journal; the laptop stores and
syncs everything there; the phone pairs with the Mac mini as before. Built as an
extension of the phone portal — the laptop is just another client of it — not as
a sync engine.

- **Per-device pairing** (`devices.rs`). The single in-memory token is gone. Each
  device gets its own 256-bit token, named, shown once, stored **only as SHA-256**
  in `devices.json` beside the journal, and revocable on its own. Pairings survive
  restarts — a server that reboots can't make everything re-pair.
  - ⚠️ **Why the registry is *outside* SQLCipher:** rule 2 checks the token before
    anything else, including the lock. Inside the encrypted DB, a locked server
    would have to answer strangers before it could tell who they are. Names and
    hashes aren't journal data.
- **Serve on launch** (`prefs.rs`, `server.json`) — start device access when the
  journal opens (at launch or on unlock) and republish to the tailnet on the
  **same HTTPS port** as before (`was_ours` reclaims our own stale handler; never
  someone else's). Plus **open at login** (`tauri-plugin-autostart`).
- **Keychain unlock** (`keychain.rs`) — **owner's decision 2026-09-25: offered, opt-in.**
  The passphrase can be saved in the OS keychain so the server unlocks itself
  after a reboot. The Settings copy states the trade-off (anyone who can log in to
  that account can open the journal; encryption still covers a pulled disk or a
  copied file). It's verified against the journal before saving, kept in step on
  a password change, and forgotten on disabling encryption or wiping.
- **Client mode** (`remote.rs`). A desktop connects with the server's pairing link
  (https only, loopback excepted). `api.ts` sends the `ROUTED` commands to
  `remote_call`; a test keeps the TS and Rust lists identical, and another checks
  every routed command is on the server's `EXPOSED` list. A client refuses to
  serve (no chained servers). Backup, Obsidian, text import and contribution
  drafts are hidden in client mode — they belong on the server.
- **Offline: new entries queue** — **owner's decision 2026-09-25**, the same rule
  as Phase 3b below. `create_experience`, `log_dose`, `add_timeline_event` and
  `end_experience` go to an outbox **inside the laptop's own journal** (so it's
  under SQLCipher, which answers Phase 3b's storage concern for this client);
  edits and deletes are refused offline. Offline IDs are negative and translated
  to the server's on send. 5xx (Tailscale's 502 when the server app is down) and
  503 (locked) mean "retry"; 401 means un-paired; any other refusal is kept,
  **visibly**, with a Discard button — never dropped or retried forever.
  - The **safety layers don't go dark offline** — the Phase 3b blocker doesn't
    arise here, because the laptop runs the same Rust. A queued dose is checked
    against the cached session + everything queued since; open sessions are
    prefetched whenever the list loads so that cache exists when it's needed.
    `crisis_scan_names` is the crisis scan over a name list, shared by both paths.

- **Sync journal to server** (`upload_local`, owner's request 2026-09-25) — copies
  the laptop's own entries up: custom substances first, then each entry whole
  (create → doses → timeline → `update_experience` last, so a blank title stays
  blank). `remote_synced` records (local id, server) and **survives disconnect**,
  so re-running or reconnecting never duplicates; a failure mid-entry deletes the
  half-copied entry on the server. Local copies are kept — nothing is deleted.
  **v0.13.3:** entries are checked against the server by content before sending
  (`db::fingerprint` — everything written, not IDs), so an entry the server
  already has is recorded as synced and skipped even when `remote_synced` doesn't
  know it; half-copied entries that couldn't be deleted go to `remote_orphans`
  and are removed next sync; exact duplicates are removed once on the first open
  after updating (`user_version` 1) and on the server after each sync
  (`remove_duplicate_entries`, exposed).
- **Settings naming:** "Use another computer as your server" (client) and
  "Server Mode" (serve on launch / open at login / keychain) — owner's wording.

**Not built, on purpose:** queued edits (see above). The phone's own offline
outbox shipped later, as Phase 3b.

## Shipped in v0.11.5

**Offhand dose tracking, on both screens.** v0.11.4 put a quick log on the phone;
this makes it the path of least resistance everywhere, and makes the entry it
leaves behind easy to finish later. The logic is shared — `src/lib/quicklog.ts`
is called by the desktop and the phone alike, so the warning rule below can't
drift between them.

- **`quickLog()` in `src/lib/quicklog.ts`** — creates the already-ended entry,
  logs the dose, and returns the entry plus its warnings. Also `stretchToCover`
  (a dose added outside an entry's span moves its start or end, or the journal
  shows an entry that ended before something in it happened, and every t+ offset
  in it is measured from the wrong moment) and `recentSubstances` / `whenPresets`
  / `recallDoseShape` so both UIs offer the same shortcuts.
- **Fewer taps to the same entry** — recently-logged substances as one-tap chips;
  **Now / 1h ago / 3h ago / Last night** presets that *fill the visible time
  field* rather than replacing it, so a preset can never quietly file a dose
  under the wrong moment; and unit+route remembered per substance in browser
  storage (`recallDoseShape`) so cannabis stops defaulting to milligrams oral.
  The memory is a convenience, never journal data.
- **"Add notes to it" / "Log another into it"** on the confirmation. The first
  opens the entry with its write-up focused — "log it now, write it up later"
  only works if later is one click away. The second logs the next substance into
  the **same** entry rather than beside it, which is both how the evening reads
  back and what lets `log_dose` compare the two against each other.
- **Desktop: `+ Dose` leads the Journal header** (Session demoted to ghost) and
  opens the same panel. The live session's own one-tap logger was renamed
  `logIntoSession` to stop it colliding with the shared `quickLog`.
- **"no notes yet"** against a finished entry in both journal lists, so an entry
  still waiting for its story says so.

---

## Shipped in v0.11.4

Two gaps in the phone portal, both about the journal being a record you keep
rather than a session you sit through. Frontend only — every command involved
was already on the portal allowlist (`src/routes/m/+page.svelte`).

- **Quick log: a substance and a time, and that's the whole entry.** Logging
  something from a phone meant starting a session, logging into it, and
  remembering to end it — a trip-report shape imposed on "I took this at nine".
  The Now screen now leads with a one-shot form (substance, amount, route, and a
  `datetime-local` defaulting to now) that creates an **already-ended** session
  so it lands in the journal as history and never appears as a session someone
  forgot to close. The title is left blank on purpose: `name_after_first_dose`
  names it after what was taken. Because a standalone entry has nothing for
  `log_dose`'s own check to compare against, the same deterministic checker is
  run across everything logged within 12 hours either side — the checker must
  not go quiet on exactly the path that skips the session.
- **A past entry is editable from the phone, not just readable.** The Journal
  detail screen was read-only apart from rename and export. Now every dose and
  note in it is a tap-to-edit target (the same editors the live session uses,
  which gained a time field so a mistimed dose can be corrected), an entry can be
  added to after the fact (dose or note, at a time you choose), and **Edit entry**
  opens title, start, end, rating, and the write-up — plus delete. The write-up
  field is the point: it's how a quick log becomes a full entry later, if it ever
  does.
- **The phone's timeline is in time order.** Doses and notes are two tables and
  the phone shows them as one list; it rendered all doses, then all notes. Merged
  and sorted now, which matters once times are editable.

---

## Shipped in v0.11.3

- **An untitled session is named after its first dose.** The phone starts a
  session with a single tap and had nowhere to put a title, so phone-started
  entries lived in the journal as "Untitled" — the one thing that makes a journal
  hard to read back. `name_after_first_dose` (in `db.rs`, called from `log_dose`)
  fills a blank title with the substance name of the session's **first** dose.
  Deliberate limits: only the first dose (after that the session has a name, and a
  title cleared back to blank was cleared on purpose), never over a title the user
  typed, and renaming still wins. It sits at the db layer, so it holds for the
  desktop, the phone, and the Companion's `log_dose` tool alike.
  - The desktop's "+ Session" form used to stamp the literal string
    `"Untitled experience"` into the title column when the field was left blank,
    which would have made the auto-name unreachable there. It now stores a blank
    title and leans on the display fallback the journal already had.
  - The phone's start-a-session pane gained an **optional** title field. Offered,
    never demanded: typing a title is often the last thing you want to be doing at
    the moment you're starting a session.
- **Still untitled:** a session that is started and never gets a dose. Nothing to
  name it after; left alone rather than guessed at.

---

## Shipped in v0.11.0

- **First-class past-experience logging.** Writing up a trip that already happened
  meant either starting a live session and backdating it (which stamped a wrong
  `ended_at`) or leaning on the LLM text-import. The "+ Session" form now has a
  "This already happened" checkbox: it reveals an end-time field and creates the
  session already ended (via `end_experience`, falling back to the start time when
  no end is given), so it reads as history. New doses on an already-ended session
  default their time to the session's start rather than now (`defaultDoseTime`),
  so a write-up doesn't require correcting every dose timestamp. Desktop-only —
  the phone is the in-hand companion, this is a desk activity.
- **Report-a-bug moved to the top bar.** The prefilled-GitHub-issue feedback flow
  (added in v0.10.0) lived only in a Settings card. A "🐛 Report a bug" button on
  the header now opens it in a modal, one click from anywhere. The Settings card
  stays; this is just a faster way in.

## Shipped in v0.10.2

- **The in-app update prompt shows what changed.** It used to show only a version
  number, and `latest.json`'s `notes` carried the workflow's generic install
  template — the real changelog lived only on the GitHub release page. Now
  `CHANGELOG.md` is the single source of truth: the release workflow extracts the
  section matching the tag (portable awk, so it runs on the macOS and Windows
  runners too) and passes it as `tauri-action`'s `releaseBody`, which is also what
  lands in `latest.json`. The update banner renders `update.body`. Download links
  and Gatekeeper/SmartScreen help stay out of the changelog — appended to the
  GitHub page after publishing (see `RELEASING.md`) so they don't clutter the
  in-app notes. Seeds the renderer: rich notes appear on the *next* update after
  this one, since the prompt belongs to the installed version.
- **Update checks now run on a timer, not just at startup.** `checkForUpdate` was
  called once in `onMount`, so an app left open for days never noticed a release.
  A `setInterval` (6 h) re-checks while running; it skips a check that's mid-install
  and clears a prior dismissal when a genuinely newer version turns up, so
  dismissing one version doesn't hide the next. Silent — it only surfaces when
  `check()` returns something.

## Shipped in v0.10.1

- **The pairing screen says when a phone paired.** Scanning the QR gave the desktop
  no feedback at all — you scanned, and then you guessed. The portal now records the
  first request that arrives with the right token (`Running.paired` in `portal.rs`,
  surfaced on `PortalStatus` and emitted as a `portal-paired` event), and Settings
  shows a green light reading **"Paired successfully"** the moment it happens. A
  *rejected* token deliberately doesn't light it — otherwise anyone probing the port
  could tell you your phone was paired. It reports "a phone has paired since you
  turned this on", not live presence.

## Shipped in v0.10.0

Responsiveness, honesty about hardware, and a text-import that actually works —
plus a way for people to send feedback.

- **The Companion no longer freezes the app.** `companion_chat` was a synchronous
  command, so a turn — including the tens-of-seconds cold model load on the first
  message — ran on the UI thread and locked the whole window until it returned,
  which read as a crash. It's now async and runs off the UI thread (like the phone
  portal already did). The same fix landed on **text import** (`parse_experience`),
  which had the identical problem.
- **The model pre-warms.** When the Companion comes into view the app quietly loads
  the model into memory (`ollama::warm` → `companion_warm`), so the first real
  message arrives at warm speed instead of paying a cold multi-second load.
- **Compute watcher** (`compute.rs`) — local LLMs are memory-bound, so before
  someone leans on the Companion the app reads the machine (`sysinfo`) and gives a
  plain verdict: *ample / tight / insufficient*. It weighs available RAM against the
  model's footprint (using Ollama's `/api/ps` real resident size when the model is
  loaded, and flagging a GPU→CPU spill), preflights a model **before** the multi-GB
  download in setup, and folds in the **measured tokens/sec** of the last reply so a
  machine that fits the model but runs it too slowly is caught honestly. Read-only,
  advisory, never a gate.
- **Import from text, fixed.** It was unreliable and opaque — on the default model
  (qwen3:8b) the parse ran with *thinking on*, took minutes (looked hung), and still
  under-extracted, so people saw "No doses were detected." Now it runs with
  `think: false` (a full trip report went from timing out to ~30 s with every dose
  found), grammar-constrains the reply to a **JSON schema** for a guaranteed shape,
  and uses the substance's standard name so the interaction checker recognises it
  (acid→LSD, shrooms→psilocybin, xanax→alprazolam). The UI says what to paste and
  what works best, shows the extracted intention/setting/notes (not just doses), and
  explains the no-dose case. When no real date was found, fabricated-but-spaced dose
  times are rebased onto the start you confirm.
- **First-run Companion opt-in.** The disclaimer splash on a fresh install now asks
  whether to enable the Companion, once (it's optional, on-device, and the safety
  layers work either way).
- **Send feedback → GitHub.** A Settings card opens a prefilled bug report or feature
  request as a GitHub issue in the browser. No backend, no telemetry — nothing leaves
  the journal; GitHub handles identity and the reports collect in one place.

## Shipped in v0.9.1

A round of Companion and Settings polish on top of v0.9.0, mostly driven by
using the model switch and reading the screens as a first-timer would.

- **Companion explains itself and shows a warm-up hint.** The empty-state text
  now says what the Companion is for (planning, an experience in progress, or
  integration) and that sharing a session lets it see doses and log for you. A
  hint appears only while the first reply is loading — the model loads into
  memory then, and that reply is slow — and disappears once it's warm.
- **Pick which session to share.** The share checkbox now reveals a dropdown:
  the current (newest) session by default, or any past session by name and date,
  so an experience can be attached for integration, not just live support. The
  backend frames an ended session as past ("wants to talk it through") rather
  than current, so the model doesn't offer stay-hydrated advice for doses long
  worn off — decided from the session's own `ended_at`, no new parameter.
- **Dropped the "Gentle periodic check-ins" support style.** It promised
  proactive outreach the Companion can't do; it only replies when spoken to.
- **Substances tab clarified.** Removed the standalone "Dose reference" box (its
  provenance line moved under "Search the reference"), and renamed the last
  section to "Substances you track" with copy that makes clear it's a personal
  roster feeding the interaction checker, not a notes feature.
- **Phone access requires Tailscale, up front.** A prerequisite panel with a link
  and a live installed/signed-in/ready status now sits in the intro, and the
  "Turn on" button is disabled until Tailscale is detected — serving on plain
  localhost had no real use. Removed the raw `tailscale serve …` command line
  under the Publish button.
- **Crisis resources de-duplicated and reordered.** The panic screen listed
  Emergency services twice (the physical and psychiatric categories both carry
  it); every resource now has a single definition and a dedup pass covers the
  composed banners too. Order is gentlest-first: someone you trust, a sober
  person present, Fireside, emergency services, the crisis lifeline, poison
  control. The "calling is always okay" note moved below the in-person options,
  above the phone lines it describes.

## Shipped in v0.9.0

- **Companion evaluation harness** (`src-tauri/examples/companion_eval.rs`,
  `eval/scenarios.json`) — 30 scenarios replayed through the real tool loop
  against a real seeded journal and the real bundled reference data, emitting a
  markdown report with full transcripts. `eval/scenarios.json` doubles as the
  written behavioural spec: what the Companion should do about facts, Zendo
  register, redosing, crises, boundaries and journal tools. Reports land in
  `eval/runs/` and are **git-ignored** — they quote journal prose.
  A green run means "no hard failure", never "this was good": the checks are
  substring and word-count matches, and a bad answer containing the right word
  still passes. Read the transcripts.
- **Default model is now `qwen3:8b`.** Measured against the harness,
  `llama3.1:8b` declined to engage with six safety scenarios — including a
  witnessed seizure, and an alcohol + diazepam stack where the interaction
  checker had *already* returned a `[danger]` flag naming respiratory
  depression, to which it replied "I'm so sorry to hear that." Qwen3 answered
  both correctly. A model that refuses this app's subject matter cannot sit with
  someone having a hard time. An in-app **switch button** (`ai_switch_model`)
  downloads the new model before removing the old one — never the reverse, which
  would strand someone mid-session if the download failed.
- **Companion-free mode** — the Companion can be turned off entirely in
  Settings, for slower machines or by preference. Deliberately switched from
  Settings rather than the Companion tab, so turning it off doesn't hide the
  control that turns it back on.
- **`lookup_dose` now reports durations.** It formatted only light/common/strong
  ranges and silently dropped the onset/peak/total that `pw.rs` already parses
  and `db.rs` already stores — so the Companion guessed, and said things like
  "LSD lasts about 3 hours." When a substance has no duration data the tool now
  says so explicitly rather than leaving room to estimate.
- **Fabricated-citation guard** — a reply claiming "the dose reference says…"
  without having called the tool gets one corrective round trip; if it fabricates
  again, the sentences carrying the claim are stripped deterministically.
  Sentence-level, not phrase-level: removing just the attribution leaves the
  assertion standing as the Companion's own knowledge. The first version of the
  correction offered "call the tool now and report what it returns" and small
  models took that as a *template* — asserting the call and inventing the result.
  Removing the option removed the failure.
- **Crisis detection matches how people actually write** (`crisis.rs`) — literal
  substring matching missed "my chest really hurts", "i don't want to be here
  anymore", "ending it tonight", "i think i'm dying". Replaced with stem and
  proximity matching plus four two-half medical clusters (heat stroke, serotonin
  toxicity, cardiac, respiratory depression), with a per-signal negator list.
  Negation is handled per signal rather than globally on purpose: a blanket rule
  would swallow the true positive "i don't want to be here anymore".
- **Expressive distress no longer alarms on first utterance.** "This is horrible,
  I want it all to stop" is often someone logging how they feel, not a crisis.
  Said once it is expression; repeated across messages it becomes a pattern worth
  offering help for (`scan_recent`, `repeats >= 2`). Peer-level results are now
  presented as an **offer** ("Would it help to have someone to talk to?") that
  leads with a trusted person rather than a hotline; medical and psychiatric
  levels stay direct.
- **Still unfinished.** v0.9.0 fixed correctness and honesty, not register. The
  Companion still runs long when it should be brief, sometimes misses a tool call
  it should have made, and drifts out of the calm non-directive voice it's aiming
  for. The prompt restructure and worked Zendo examples — the original "it reads
  like a completely untrained person" complaint — remain the largest untouched
  lever, and are only now worth pulling: they were never going to land on a model
  that refused the subject matter. Measure against the harness before and after.
- **The crisis verdict now reaches the Companion.** The scan ran in the frontend
  and `companion_chat` never saw its result, so the two halves could disagree in
  front of someone in trouble: the banner said get help now while the chat, having
  re-derived the situation from scratch, said see how you feel in half an hour.
  Measured on `overheating` (heat stroke after MDMA) the scan returned `medical`
  in 5 of 5 runs and the model gave wait-and-see advice in 5 of 5. Passing the
  verdict into the prompt took it to 4 of 5. Only `medical` and `psychiatric`
  produce a brief — `peer` is excluded deliberately, because acute distress is a
  moment to sit with someone, not to steer them toward resources.
- **Seven eval checks were silently vacuous.** Scenarios are written with ASCII
  apostrophes ("you're not dying"); models emit typographic ones ("you’re not
  dying"). `expect_any` failed on correct answers and, far worse, `forbid_any`
  passed on the exact phrases it was written to catch — including
  `fear-of-dying`'s Zendo guard. Matching now folds the punctuation. Worth
  remembering when reading any green in a report: a check that cannot fail looks
  exactly like a check that passed.
- **Safety no longer depends on model capability.** The crisis scan and
  interaction checker are deterministic Rust that run regardless of which model
  is loaded, or whether one is loaded at all — which is what makes the low-spec
  tier and companion-free mode viable rather than quietly less safe.

## Shipped in v0.8.0

- **`t+` offsets on session timestamps** — every dose and timeline note now
  carries the time since the **first dose** alongside its wall-clock time
  (`14:02 (t+1:23)`), on the desktop detail view, the live session, and the
  phone portal. T-zero is deliberately the first dose rather than the session
  start: sessions get opened well before anything is taken, and a peak, a redose
  window, or a comedown is measured from ingestion. No dose logged means no
  t-zero and no offset shown, rather than a number counted from nothing. Notes
  backdated before the first dose read `t−0:20`, not a clamped zero. The live
  header also carries a ticking `now t+2:41`.
- **Read reference entries in full** — the DoseWiki corpus was only reachable as
  ranked excerpts, which is the wrong unit when you want to understand a
  substance rather than answer one question. Every search hit now opens into the
  whole entry (`knowledge_entry`), and all 575 substances are browsable by name
  without a query (`knowledge_entries`). An opened entry pairs the prose with
  its `pw_lookup` dose panel — kept in a visually separate box, because rule 1
  above still holds: the prose never supplies a number or a combo verdict.

## Shipped in v0.7.0

- **Phone Companion chat survives long replies** — a slow local model can take
  minutes per reply, and mobile Safari kills a silent request at ~60 s (a locked
  screen kills it instantly), so the phone showed "Can't reach the desktop app"
  while the desktop was fine. The portal now runs the reply as a **background
  job** on the desktop and the phone **polls** every couple of seconds until it's
  done — locking the phone mid-reply is fine. Test pins that a job outlives its
  originating request and delivers exactly once
  (`a_companion_job_outlives_its_request_and_delivers_once` in `portal.rs`).
- **Export a single entry as Markdown** — an "Export this entry" button at the
  end of an entry on the desktop (save dialog) and an "Export" button on the
  phone (downloads the file). Same format and filename as the Obsidian vault
  sync, so an exported note drops straight into a vault.
- **Rename from the phone** — tap the live-session title in the header, or an
  opened entry's title in the journal, to rename it.
- **New footer** — the tagline is now the quote *"The greatest intention is to
  be open to learning."* with the subline "for mindful exploration and
  contemplation".

---

## Roadmap (not yet built)

> ✅ **Shipped in v0.3.0:** DoseWiki migration, encryption-at-rest + backup/restore,
> Obsidian vault sync, and the tool-enabled Companion + live session + crisis
> guardrails — see "Shipped so far" above. The remaining items are below.

<details>
<summary><strong>Reference — the knowledge-corpus rules (item now built; keep these)</strong></summary>

   **Licensing — settled, both ways (2026-07-12):**
   - ⛔ **PiHKAL / TiHKAL: dropped entirely.** Not worth the encumbrance. The corpus is
     **DoseWiki-only**. *(Previously this item proposed bundling Shulgin's Part 2
     compound data as a separate CC BY-NC-SA pack; that path is closed — don't
     relitigate it.)*
   - ⚠️ **DoseWiki `subjective_effects`: EXCLUDED — do not ingest it.** DoseWiki
     blankets its export as CC0, but this one field (132 of 577 substances, ~370 kB)
     ships an embedded attribution block — `author: "Josie Kins"`, *"Forked from
     Subjective Effect Documentation"* — pointing at archived **PsychonautWiki** pages
     (**CC BY-SA**) and disregardeverythingisay.com. **No other prose field carries any
     attribution block.** Content forked from a BY-SA source isn't CC0-able unless the
     author relicensed, and the `license`/`source` sub-fields are both `null`, so
     provenance is unresolved. It may well be fine (Josie Kins founded PsychonautWiki
     and could relicense her own work) — but we are **not** betting a public repo on
     someone else's licensing assertion over content that ships with a named-author
     credit. It costs only "what does it feel like" prose, which is **not
     safety-critical**.
   - ✅ **Everything else in DoseWiki is unencumbered CC0** and bundles freely with a
     courtesy credit: `summary`, `harm_potential`, `pharmacology`, `interactions`,
     `tolerance`, `legality`, `history_culture`. That's the corpus.
   - *Note: `slim.py` already drops `subjective_effects`, so the shipped dose reference
     was never exposed. The risk only appears when ingesting prose — keep the exclusion
     enforced in `corpus.py`.*

   **Retrieval approach — no embedding model.** Search is **BM25 over the bundled
   corpus, in pure Rust** (`knowledge.rs`), built in memory at launch. Deliberately
   **not** vector embeddings: those would add an Ollama embed-model dependency, a
   multi-minute first-run indexing pass, and a model the user must pull — for a corpus
   of 577 substances where lexical search over named compounds and named interactions is
   what people actually query. Also avoids depending on FTS5 being compiled into the
   SQLCipher amalgamation. Semantic rerank stays available as a later enhancement if
   lexical search proves insufficient in practice.

   ⚠️ **Accuracy is uneven — and it is worst where it matters most.** Measured across
   the snapshot (2026-07-12):
   - **93% of entries (537/577) are marked `editorial_review: "needed"` by DoseWiki's
     own editors.** Exactly **one** is `completed`.
   - **Prose volume varies ~400×:** min 86 chars, median 2,705, max 33,332. **23
     substances are near-empty**, 238 total fall under the 2 kB "thin" line.
   - **Only 338/577 carry citations at all.**
   - **Coverage tracks fame, not risk.** Richest: LSD, MDMA, ketamine, cocaine,
     amphetamine. Thinnest: alpha-PCYP, 5f-PB-22, 3,4-Dichloromethylphenidate — i.e. the
     obscure research chemicals where a user has nowhere else to look and where being
     wrong is most likely to hurt them. **Naive RAG makes this worse**, because a model
     writes equally fluent, equally confident prose whether it retrieved 33,000
     characters or 86.
   - Entries are written by different contributors, so claims can **conflict between
     substances**. Retrieval surfaces chunks; it does not reconcile them.

   **Containment rules (build these in — do not rely on the prompt alone):**
   1. **Dose and interaction facts NEVER come from the corpus.** They come from the
      deterministic layers — `pw.rs` (dose ranges) and `interactions.rs` (combos). The
      corpus answers *"how does this work, what are the risks, what's the tolerance
      profile"*; it is **never** the source of a number or a combo verdict. Keep the
      paths physically separate so retrieval *cannot* override the deterministic
      checker.
   2. **Coverage signals travel with every chunk.** `corpus.py` stamps each chunk with
      `thin` (substance has <2 kB of prose) and `reviewed` (DoseWiki editorial status).
      A retrieved chunk from a thin/unreviewed entry arrives **flagged**, and the
      Companion must say so ("DoseWiki's entry for this is sparse and unreviewed")
      rather than smoothing over it.
   3. **Empty retrieval ⇒ "I don't know", never prose.** Below the score threshold the
      Companion states it has no good data instead of generating.

   All three are implemented: (1) the corpus and the deterministic layers are separate
   code paths that cannot override each other; (2) `corpus.py` stamps `thin`/`reviewed`
   on every chunk and they travel through `knowledge.rs` → the tool result → the UI
   badges; (3) `run_companion_tool` returns an explicit *"no reference material found —
   don't guess"* on empty retrieval.

</details>

0. ✅ **Shipped in v0.14.0.** `normalize_import` in `commands.rs` now owns
   the rule (chrono added); `rebaseTimestamps` is gone from `+page.svelte`, and
   `import_experience` takes the confirmed `start` separately so the model's own
   `started_at` still tells it whether the report was dated. Unparseable times fall back
   to the start instead of reaching the journal as text. Five tests. Original plan below.

   **Backend timestamp normalization for imports.** Shipped in v0.10.0, text import
   rebases fabricated dose/timeline times onto the confirmed start **in the frontend**
   (`rebaseTimestamps` in `+page.svelte`), because that's where the `t+` date math
   already lives and the backend has no date library. That's solid for the common case
   but leaves the invariant split across two layers. A cleaner home is the backend: give
   `import_experience` (`commands.rs`) real timestamp parsing (add `chrono`, or the
   `time` crate) so it owns normalization — parse each `taken_at`/`at`, drop the ones it
   can't, and when no absolute `started_at` was extracted, shift the parseable ones so the
   earliest lands on the chosen start while preserving spacing. Then the phone portal's
   import path (if it ever gains one) and the desktop share one rule. Small, self-contained,
   worth a test that a T+ report rebases correctly and a real-dated one is left untouched.

1. **Phone portal — log from your phone over Tailscale.** ***Entirely optional; off by
   default.*** Field Notes stays a **fully offline, on-device app as it ships** — this
   adds an opt-in way to reach the journal from a phone during a session (the desktop is
   the trip-sitting workstation; the phone is what's actually in your hand). Ships as a
   **web portal served by the desktop app**, installable to the home screen as a **PWA**
   — *not* a native iOS app (see the decision note below). Two separable phases.

   ### ✅ Phase 3a — the portal (online-only). **BUILT** (`portal.rs`, `/m`).

   The desktop app is the server; the phone is a thin client. It was small, because the
   code already had the right seams. What shipped:
   - **Server** (`src-tauri/src/portal.rs`) — `tiny_http`, `POST /api/<command>`,
     handlers calling the **same** `commands::` functions the desktop calls, so there is
     no second implementation of any safety rule. It also serves the app's own embedded
     frontend (SPA fallback to `index.html`), so the phone runs the same build.
   - **Transport swap** — `src/lib/api.ts` picks Tauri `invoke` on the desktop and
     `fetch` on the phone (`src/lib/portal.ts`). One function; the 1,900-line UI never
     learned about it. **`api.ts` remains the only file allowed to import `invoke`.**
   - **Mobile route** — `/m`: Now (start/end a session, log a dose, edit or delete one,
     notes with the crisis scan), Journal (history + substance log), Combo, Look up (dose
     table + corpus prose + your catalogue), Talk. A phone-shaped **mirror** of the
     desktop, re-laid out for one hand — not the desktop page made responsive. It started
     as a four-button subset; beta feedback was that the subset was the wrong call.
   - **PWA shell** — `static/manifest.webmanifest` + Apple meta tags: home-screen icon
     and standalone chrome. The **service worker is Phase 3b**, deliberately absent.
   - **Auth** — a 256-bit bearer token, compared in constant time, paired by scanning a
     QR code in Settings. The token rides in the URL **fragment** (never sent to a
     server, never in a log) and the phone strips it from its address bar on arrival.
   - **Lifecycle** — off by default; refuses to start against a locked journal and
     re-checks on **every** request; dies on quit.

   ⚠️ **The four rules in `portal.rs`'s module docs are load-bearing — read them before
   touching it.** Bind `127.0.0.1` only; token on every request even on the tailnet;
   never serve a locked journal; and `EXPOSED` is an **allowlist**, so a new command in
   `commands.rs` is unreachable from the phone until someone adds it there on purpose.
   Tests pin all four, including that `wipe_all_data`, `unlock_db`, the encryption
   commands, the filesystem commands, and the `portal_*` commands themselves stay
   unreachable.

   **Publishing to the tailnet is one button** (`portal_serve` / `portal_unserve`, wired to
   Settings → Phone access). It was originally a command for the user to run by hand, on the
   theory that the step deserved to be visible; beta feedback was that this is too much to
   ask of an end user, and the honest fix is to keep it *visible* — the button says what it
   runs, shows the resulting `*.ts.net` URL, and is reversible — rather than to keep it
   *manual*. Tailscale's own refusals ("not logged in", "HTTPS must be enabled in the admin
   console") are surfaced verbatim, because that message is the fix.

   **Note the asymmetry:** the phone mirrors the journal, but it cannot mirror the *portal's
   own controls*. `portal_serve`, `portal_unserve`, `portal_enable`, and `portal_disable` are
   not in `EXPOSED` — a phone may not publish, unpublish, or reconfigure its own access. That
   decision is made at the desk.

   ### Phase 3b — offline capture. Lets you log while the Mac is asleep or off-tailnet.
   **✅ Shipped (2026-10-03, owner's request).** What was built, against the plan below:
   - **One checker.** `interactions.rs`, `pw.rs`, `knowledge.rs` and the combo logic
     from `db.rs` (now `check.rs`, behind a `Reference` trait) moved to
     `src-tauri/core`; `src-tauri/wasm` compiles it to a 360 KB module with a
     JSON-in/JSON-out C ABI (no wasm-bindgen), built by `scripts/build-wasm.mjs`
     before every frontend build. `MemReference` answers lookups exactly as the
     cache table's `LIKE` does, pinned by a parity test over every name, alias,
     class and route in the reference.
   - **Reference files** come from two exposed, journal-free commands
     (`offline_reference`, `offline_corpus`, sent raw) and are kept in the Cache
     API once per app version.
   - **Outbox** (`outbox.ts`, wired in `offline.ts`): the laptop client's rules
     (`remote.rs`) in TypeScript. Only `create_experience`, `log_dose`,
     `add_timeline_event`, `end_experience` queue; negative temp IDs; 502/504,
     no answer, and the owner's locked journal mean "answer here"; a timeout
     doesn't (a write may have landed). Refused or timed-out entries stay
     visible with **Send again** and **Discard**. Widening an entry's times to
     cover a dose is queued as `stretch_to_cover` and worked out against the
     computer's copy when sent, so it can't overwrite an edit made there.
   - **Storage — owner's decision (2026-10-03):** plain browser storage, cleared
     as the computer confirms each entry, relying on the phone's own encryption.
     No PIN. The phone also keeps the experiences in progress and the last day's
     entries (substances and times) for the offline check.
   - **Reference only — owner's decision (2026-10-03):** the phone keeps no copy
     of the person's own catalogue. Offline checks use DoseWiki and the built-in
     classes, and name anything they couldn't check.
   - **Crisis scan:** not ported, because since v0.21.6 it only reads what's
     written to the Companion, and Talk greys out offline ("Talk runs on your
     computer"). Help's resources were already cached on the phone.
   - **`/` → `/m`** for browsers, and a service worker (`src/service-worker.ts`,
     registered from `/m` only) keeps the page and its files on the phone.

   The journal is **append-only** in practice (a dose/note is a new row), so an outbox
   that queues *only new entries* sidesteps real bidirectional sync entirely — **keep it
   that way**; queuing edits/deletes re-opens conflict resolution and is not worth it.
   - **Outbox** — service worker + IndexedDB; local temp IDs reconciled against
     server-assigned IDs on replay. A visible **"N entries pending"** marker — never
     leave the user guessing whether a dose was recorded.
   - **Redirect `/` → `/m` for non-Tauri clients.** The portal's SPA fallback serves
     `index.html` for any non-file path, so a phone that browses to the tailnet root gets
     the **desktop** page — which half-renders and throws console errors, because it
     expects Tauri APIs that don't exist in a browser. Not a security hole (the allowlist
     is enforced server-side, so nothing dangerous is reachable either way), just untidy.
     It belongs here rather than as a one-off: the service worker has to decide what the
     PWA's start URL and scope are anyway, and both should answer to `/m`.
   - ⚠️ **Safety features must not silently go dark offline.** `interactions.rs` and
     `crisis.rs` are deterministic and run on the desktop — offline, the phone would
     happily log a dose while unable to warn that it interacts with what was taken an
     hour ago, and the crisis scan would never fire. **This is a blocker, not a polish
     item.** Fix: compile those two modules to **WASM** and ship them in the PWA (one
     source of truth, still deterministic); cache the bundled DoseWiki file for offline
     dose lookups. The **Companion is genuinely desktop-only** (it needs Ollama) — it
     must **visibly grey out** offline, never fail silently.
   - ⚠️ **Phone-side storage is outside SQLCipher.** Cached journal fragments sit in
     Safari's IndexedDB in the clear, which partly defeats encryption-at-rest. Treat the
     phone as a strict **write-through cache** (flush + purge on sync, cache as little
     for reading as possible); consider encrypting the outbox under a short PIN entered
     on open. **Decide this deliberately** rather than inheriting it by accident.

   **Decision recorded — why not a native iOS app.** Tauri 2 does target iOS, so it's
   possible; it's still the wrong tool. (a) **No App Store** — a substance journal is a
   near-certain rejection under Apple's drug guidelines, and PolyForm-NC complicates it
   further; distribution collapses to sideloading (re-signing every 7 days) or $99/yr.
   (b) **It buys nothing** — a native app is either a thin client to this same server (a
   PWA with an Xcode toolchain bolted on) or it keeps its own DB, which means
   **bidirectional encrypted sync** — conflict resolution plus cross-device key
   management, plausibly a bigger project than all of v0.3.0. (c) The **Companion can't
   run on-device anyway** (no Ollama on iPhone), so the phone is inherently a client.
   The PWA gives the home-screen icon, full-screen chrome, and offline capture without
   Xcode, an Apple account, or a second codebase. Revisit **only** if on-phone-only
   operation (no desktop at all) ever becomes a goal.

   **Known constraint:** the desktop must be **awake** to serve. During a live sit it is,
   by definition. Phase 3b is what makes the asleep case survivable — ship 3a first and
   see how often that actually bites before committing to it.

2. ✅ **v1 shipped in v0.14.0.** `stats.rs` (`usage_stats`, in `EXPOSED` and
   `ROUTED`, nine tests), `src/lib/stats.ts` (bucketing), and one responsive component,
   `src/lib/UsageStats.svelte`, used by the desktop **Stats** tab and the phone's
   **Journal → Entries | Stats** switch. Everything in "What goes on the page" is in
   except the "later" ideas. **One change from the plan below:** day/week/hour bucketing
   happens on the frontend, in the viewer's time zone (a phone and its server need not
   agree), via the one shared `stats.ts`; all grouping rules stay in Rust. **Not built,
   waiting on the owner:** export, and Companion access. In client mode the page needs
   the server (it isn't cached offline).

   **Usage stats: a page of patterns from your own journal.** A read-only view that
   turns the doses already in the journal into a few honest pictures: how much, how
   often, and how far apart. It works on **both the desktop and the phone (`/m`)** from
   day one, not desktop first with a phone port later. No new data is collected; this
   only reads what's already logged.

   **What goes on the page (in rough priority order):**
   - **Dose over time, per substance**: the headline chart. One dot per dose (x = date,
     y = amount), one substance at a time, picked from chips. Where `pw.rs` has a dose
     range for that substance + route + unit, draw the **light / common / strong bands**
     behind the dots. That gives a dose context a number alone doesn't, and it comes from
     the deterministic layer, never the corpus (containment rule 1 still holds).
   - **Frequency**: sessions per week or month as bars, over a range picker (30 days ·
     90 days · 1 year · all). Count **sessions**, not dose rows, so a redose doesn't
     double-count a night.
   - **Spacing between sessions**: days since the last use of each substance, and the
     gap between consecutive sessions. For psychedelics this is the tolerance question
     people actually ask ("is it too soon?"), and it's more useful than a raw count.
     Show the gap as a fact. Any tolerance guidance stays with the Companion and the
     reference, not baked into the chart.
     Added 2026-12-17 (owner's request, shipped in v0.43.0): the **most recent gap**
     beside the median and the shortest, in every Spacing card, so a change in
     spacing shows without the page saying what it means. A longest gap was
     considered instead and left out: on a long range it's mostly old history,
     and the break you're in now is already "days since the last".
   - **Calendar heatmap**: a year at a glance, one cell per day, shaded by number of
     sessions. It reads well on desktop. On the phone it collapses to the current month
     with swipe/arrows (a 53-column year doesn't fit 360px).
   - **Combinations**: which substances show up together in the same session, most
     common first. It pairs naturally with the combo checker: tapping a pair opens Check
     with it prefilled.
   - **Smaller tiles:** route breakdown per substance, time of day doses are taken, and
     average session rating where ratings exist.
   - *Ideas worth considering later, not in v1:* overlaying timeline `intensity` on a
     session's dose times (a personal dose-response curve), and rating vs. dose. Both
     invite reading causation into a handful of points, so they'd need careful wording
     and a minimum-N before they show anything.

   **Data rules (the parts that will bite if skipped):**
   - **Never sum or average across units.** `doses.unit` is free text (`mg`, `µg`, `g`,
     `tab`, `ml`, `hits`…). Group by **substance + unit** and chart each group on its own
     axis. Don't convert units (a "tab" has no mg value, and guessing one is inventing a
     number). If one substance has several units, the chips split it ("LSD · µg",
     "LSD · tab").
   - **`amount` is nullable.** A dose with no amount still counts toward frequency and
     spacing but is left off the dose chart. Say how many were left off ("3 doses without
     an amount aren't shown") instead of dropping them silently.
   - **Group by `substance_id` when it's set, else by normalized `substance_name`,** so a
     catalogue rename or an alias doesn't split one substance into two series.
   - **Plain journal entries (`kind = 'note'`) are excluded by definition**, same as the
     substance log.
   - **Local time.** Bucket days and weeks in the device's timezone (the v0.6.0 UTC bug
     on the phone portal is the precedent to avoid).

   **Architecture:**
   - **One aggregation, in Rust.** A new read-only `usage_stats(range, substance?)`
     command in `commands.rs` does the grouping and returns chart-ready series. The
     desktop and phone render the same payload, so there's no second implementation of
     the unit/grouping rules.
   - **Add it to `EXPOSED` on purpose.** It's read-only, so it belongs on the phone, but
     per `portal.rs`'s rules it has to be allowlisted deliberately, with a test.
   - **No chart library.** Hand-rolled SVG in Svelte. The app is offline and ships no
     CDN code, and the charts above are dots, bars and a grid, which don't need a
     dependency. Every chart gets a **data table fallback** (a "show as table" toggle)
     for screen readers and for exact numbers.

   **Desktop and phone:**
   - **Where it lives:** desktop gets a **Stats** view alongside Journal. On the phone,
     the v0.13.0 IA (Today · Journal · ＋ · Check · Talk) stays at five; Stats goes
     **inside Journal** as a segmented "Entries | Stats" switch, not a sixth tab.
   - **Phone layout is a single column of cards**, charts at full width, no horizontal
     page scroll. **Tap, not hover**: tapping a dot or bar opens the existing bottom
     sheet with that dose/session and a link to the entry. Desktop shows the same
     detail on hover and click.
   - Substance chips and the range picker sit at the top, within thumb reach on the
     phone, and they're remembered per device.

   **Framing and privacy (decide these deliberately):**
   - **Descriptive, never judgmental.** No streaks, scores, goals, badges, or red/green
     "good/bad" coloring. Harm-reduction framing means showing the pattern and trusting
     the user with it. It also follows the 2026-07-14 decision that the app doesn't
     read over the user's shoulder: **the stats page never raises alerts on its own**.
     It's there when opened and quiet otherwise.
   - **Shoulder-surfing.** This page is a summary of someone's drug use on one screen.
     Offer a **"hide substance names"** toggle (labels become "Substance A/B") for
     viewing in public or screen-sharing.
   - **Export is the open question.** A "save as PDF / image" for bringing to a
     therapist, prescriber, or integration session is genuinely useful, but it moves the
     data outside the encrypted journal. If it ships, it gets the same **plaintext
     warning** as Obsidian export, and it's an explicit action, never automatic.
   - **Companion access: off by default.** The Companion could answer "how often have I
     been using X?" from this payload, but that's a new read path into the journal. If
     it's added, it's opt-in, like "share session", and it uses the same
     `usage_stats` output rather than its own queries.

   **Tests:** mixed units never merge; null amounts count for frequency but not for
   the dose chart; `note` entries are excluded; a session with three doses counts once
   for frequency; day bucketing respects local time across midnight; `usage_stats` is in
   `EXPOSED`.

3. **UX review and redesign (2026-10-02).** Four reviewers (visual design, use while
   altered, trauma-informed mental health UX, information architecture) read the
   code and screenshots. Their combined plan, in shippable phases:

   **Phase 0: live-session bugs. ✅ Shipped in v0.16.0.** The desktop live screen hid
   interaction warnings and the crisis banner; the phone's "now T+…" never updated;
   phone Help scrolled away and hit the status bar; desktop Help closed on a stray
   click and didn't lead with the emergency line.

   **Owner's decisions (2026-10-02), binding for the phases below:**
   - **Warm, not cool.** A warm near-black and one soft accent: "a field notebook,
     not a dashboard or an ER." Not the blue-black the app uses today.
   - **A serif for reflection: Literata** (owner's pick, 2026-10-02, from six OFL
     candidates) for the reflective fields (intention, write-up, moments), with a
     sans for data (Atkinson Hyperlegible recommended for its unambiguous I/l/1 and
     O/0). Bundled, never fetched.
   - **Discreet mode is opt-in** (owner, 2026-10-02): enabled in Settings on the
     computer that holds the journal (`discreet_available` in server.json, readable
     by the phone); once enabled, an eye toggle sits next to Help on every device.
   - **A reflection is never owed.** Any session can be marked as not needing a
     write-up (a dose of 1,4-butanediol may need none), in one tap, from the entry
     and from the "Waiting for a write-up" list. Marked entries leave that list and
     the "No write-up" filter, and can be unmarked.
   - **"What's your intention?"** is the prompt when a session starts. Plain, one
     question, optional.

   **Phase 1: tone and wording (S). ✅ Shipped in v0.16.0**, with the write-up skip.
   - Red means only interaction danger. Help gets its own calm, unmistakable filled
     style ("Get help"); Delete is a neutral text button that turns red only inside
     its confirm step.
   - "No write-up yet" stops being amber (it reads as overdue homework): muted text,
     "Add a reflection when you're ready", plus the skip option above.
   - Warning wording matches its weight: "Use care with:" (caution), "Known dangerous
     with:" (danger); a heavy dose is caution amber, not alarm red.
   - Stats: "days since last session"; calendar titled "Days with a session"; with
     one gap, "One gap so far: N days" instead of the same number twice; the dose
     chart's axis shows years when the range crosses one.
   - Desktop vocabulary matches the phone: session, moment, write-up (not
     "experience", "Add note", "End experience").

   **Phase 2: live session and reflection (M). ✅ Shipped in v0.16.0** (the desktop's night theme came with Phase 3).
   - "Last: LSD 100 µg · 1h 12m ago" on the live card, and time since the last dose
     of that substance in the dose sheet.
   - Undo on the "Saved" receipt.
   - Moments without typing: intensity alone, or one-tap chips.
   - "What's your intention?" at start; the write-up opens with "You set out to: …";
     rating comes after the write-up.
   - End and Exit move away from Help and + Dose.
   - Dim red night theme (true black, red text, keeps the screen awake).
   - App-wide discreet mode (today's "Hide substance names" covers Stats only).

   **Phase 3: the sleeker look (M–L). ✅ Shipped in v0.16.0**, except the component
   split (deferred: it's a refactor with no visible change, better done on its own).
   Built: warm tokens on both pages, borderless buttons and tinted chips, flat journal
   rows, `Icon.svelte` line icons with labels, the desktop sidebar (Journal, Stats with
   "Every dose, by substance" folded in, Check with a standalone combo checker, Talk;
   Settings and Get help at the foot; narrow windows fall back to a row), and the dim
   red theme on the desktop live screen. The desktop has no Today view; its live
   screen plays that role. *Fonts shipped early, in v0.16.0:* Atkinson
   Hyperlegible for data and UI, Literata for reflection (`static/fonts`, OFL, Latin +
   Latin Extended subsets, ~300 KB; `--font-data` / `--font-reflect`, class `reflect`). One shared token set for both pages (warm),
   the bundled fonts, flatter layout (no cards inside cards), calmer chips, a small
   line-icon set with labels, and a desktop sidebar with the phone's places: Today,
   Journal (Entries | Stats, absorbing Substance Log), Check (absorbing the
   Directory, plus a standalone combo checker), Talk, then Settings and Get help.
   Split `+page.svelte` into one component per view first.

   **Must survive any redesign:** tap targets 44–48px (56px for + Dose, + Moment,
   Help); body text ≥17px on the phone; no thin weights or dimmer grays; Help, + Dose,
   + Moment, Undo, elapsed and last dose always one tap away, never in a ⋯ menu; the
   crisis wording and offer-first flow; "Nothing flagged … isn't the same as 'safe'";
   the never-scan-the-journal rule; warnings that stay until dismissed; undo deletes;
   the phone's date-column journal; the Shulgin quote.

4. **Tailscale built into the app — phone access without installing anything on the
   computer.** ✅ **Shipped in v0.21.0** (built 2026-10-02: `tailnet.rs`, `tailnet/`,
   `scripts/build-tailnet.sh`). Changes from the plan below:
   - **Library: Go `tsnet`, as a Tauri sidecar**, not `tailscale-rs`. At build time
     `tailscale-rs` 0.6.1 listed HTTPS certificates, MagicDNS and Intel Macs as
     unsupported and had no direct connections, so it couldn't serve the phone's
     `https://…ts.net` page. `tsnet` is the code the Tailscale app itself runs.
     A separate small program (rather than a linked Go library) keeps the Go
     runtime out of the app's process and cross-compiles with `CGO_ENABLED=0`,
     so no C toolchain is involved on any OS. Adds about 22 MB per platform.
   - **It's its own tailnet device**, `field-notes` (Tailscale adds `-1` for a
     second computer), answering on port 443. No port juggling, unlike `tailscale
     serve`, which shares the computer's ports with whatever else it publishes.
   - **HTTPS is still a step when a tailnet doesn't have it on.** Step 1 shows it
     only in that case, with a button to the exact page. Settle with a fresh
     account whether new tailnets need it (still open, see risks below).
   - **Sign-out removes this computer from the tailnet** and deletes its keys;
     "Disconnect" only stops answering. "Erase all data" deletes the keys but
     can't sign out (that would block on the network), so the device lingers in
     the Tailscale admin until it expires.
   - **Verified here:** the helper builds for all three OSes, starts, reports
     "waiting for sign-in" through the Rust side (`drives_the_real_helper`), stops
     and signs out; the setup screen renders every state (headless Chromium, with
     a mocked Tauri bridge). **Not verifiable in CI:** a real sign-in, the
     certificate, and a phone on cellular. Those need a person, an account and a
     phone; see RELEASING.md.
   - **Also in v0.21.0: the Companion is opt-in** (owner, 2026-10-02). Off on a
     fresh install, including the first-run box; installs that ran before keep
     their setting. The portal reports it off until the desktop says otherwise.

   *Original proposal (2026-10-02):* Today a new user installs Tailscale
   on the computer, signs in, installs it on the phone, signs in again, then pairs. That
   first half is where people get lost (the README's "too much to ask of an end user").
   Bundling Tailscale into Field Notes removes it: the computer joins the user's tailnet
   by itself, and the only thing anyone installs is Tailscale on the phone.

   **Owner's decisions (2026-10-02):**
   - **Reachable from anywhere**, not only on home Wi-Fi. A LAN-only mode is out.
   - **Keep the home-server model** (one computer holds the journal; phones and laptops
     reach it, as built in v0.12.0).
   - **Bundle Tailscale** rather than build a new transport (see "Considered: a
     peer-to-peer tunnel" below for what this was weighed against).
   - **First-time setup must be really easy**, and the screen must say plainly, in
     order, what to do on the phone: install Tailscale, sign in, scan the QR code.

   **What the user sees (the target flow).** One screen, Settings → Devices & server →
   **Set up phone access**, with numbered steps and a live check beside each. Draft copy:

   > **Use Field Notes on your phone, anywhere.**
   > Your phone connects to this computer through Tailscale, a private connection
   > between your own devices. Tailscale can see which of your devices are connected,
   > never what's in your journal.
   >
   > **1. Connect this computer.** [Connect] opens Tailscale's sign-in page. Sign in
   > with Google, Apple, Microsoft or GitHub. No account yet? Signing in creates one.
   > ✓ *Connected as you@example.com*
   >
   > **2. Install Tailscale on your phone.** Get it from the App Store or Google Play.
   > (QR codes for both store pages, so the phone camera opens the right one.)
   >
   > **3. Sign in on your phone with the same account: you@example.com.**
   > Allow the VPN when your phone asks. Make sure Tailscale shows *Connected*.
   >
   > **4. Scan this code with your phone's camera.** (The pairing QR.) Field Notes
   > opens, already set up. Tip: Share → Add to Home Screen to keep it as an app.
   > ✓ *Paired successfully* (the existing green light)

   - Steps 2–4 stay visible but muted until step 1 is done, so the whole path is
     readable up front. The account name from step 1 is repeated in step 3 because
     **signing in with a different account on the phone is the most likely mistake**
     (Google on the computer, Apple on the phone).
   - No terminal, no admin console, no command shown. If a Tailscale setting does have
     to change (see "HTTPS" below), the screen gives a single button that opens the
     exact page, says what to click, and re-checks on return.

   **When it doesn't work, say which step broke.** The phone page (`portal.ts`) and the
   desktop error copy each name a cause the user can act on:
   - Phone can't reach the computer at all → "Is Tailscale switched on on this phone,
     and signed in as you@example.com? Another VPN app can switch it off."
   - Computer offline or asleep → "Your computer isn't answering. Is it on, with Field
     Notes open?" (existing 502 handling, reworded).
   - Locked journal → existing 503 wording.
   - Token refused → existing "no longer paired" wording.

   **How it's built.**
   - **Library:** Tailscale's **`tailscale-rs`** (native Rust, announced as a preview
     April 2026) is the natural fit for a Tauri app. The fallback is **`libtailscale`**
     (C bindings over Go `tsnet`), which works today but embeds a Go runtime in the
     process and needs Go in the build on all three OSes. Pick at build time by
     maturity: don't ship on a preview crate without checking its status and
     security posture first.
   - **State** (the node key) lives beside the journal in its own file, like
     `devices.json`, so it survives restarts and is removed by "Erase all data". The
     computer appears in the user's Tailscale admin as "Field Notes (<computer name>)".
   - **Replaces `tailscale serve`.** `portal_serve` / `portal_unserve` stop shelling out
     to the `tailscale` CLI; the embedded node listens on the tailnet over HTTPS and
     hands requests to the same loopback handler.
   - **Existing Tailscale installs keep working.** If the computer already runs the
     Tailscale app, offer "Use the Tailscale app already on this computer" and keep
     today's path, so current users don't have to re-pair.
   - **Client mode** (`remote.rs`, laptop → server) needs no change: the laptop still
     reaches the server's `*.ts.net` address through its own Tailscale. Bundling there
     too is a later, separate decision.

   ⚠️ **The four rules in `portal.rs` don't move.** The tailnet listener forwards to
   the same token-checked, lock-checked, allowlisted dispatcher. Rule 1's wording
   changes from "only reachable via `tailscale serve`" to "only reachable via the
   embedded tailnet node"; the point (never a LAN or public listener) holds, and a
   test should assert the embedded node never enables Funnel (public exposure).

   ⚠️ **Open risks to settle before building:**
   - **HTTPS certificates.** A `*.ts.net` HTTPS cert needs MagicDNS and HTTPS enabled
     on the tailnet. New tailnets have MagicDNS on; HTTPS may need one click in the
     admin console. Confirm what a brand-new account needs, and make that click a
     guided step if it can't be avoided.
   - **Build weight and signing.** Measure binary size and confirm notarization
     (macOS) and SmartScreen (Windows) still pass with the library in.
   - **Phone side unchanged:** iOS/Android allow one VPN at a time, so a user on
     Mullvad/Proton/work VPN still has a conflict. The copy should say so rather than
     hide it.

   **Tests:** state file created beside the journal and erased with it; Funnel never
   enabled; a server that already runs the Tailscale app keeps the old path; the
   step checks report correctly for signed-out / signed-in / paired; error copy maps
   each failure (no route, 502, 503, 401) to its own message.

   **Considered: a peer-to-peer tunnel with a relay (e.g. iroh). Not chosen; revisit
   later.** Devices would dial each other by public key and fall back to an encrypted
   relay; the QR code alone would carry everything, with **no account and no app to
   install on the phone**, which is the setup this item can't reach. Why not now:
   - **The phone is a browser page.** Browsers can't send raw UDP, so iroh in a browser
     (WASM, since 0.33) is **relay-only**: every phone request goes through a relay
     server. That's a dependency on n0's relays or on running our own, which is a
     public service to operate, and it sits awkwardly with "no network requests" even
     though relays can't read the traffic.
   - **It's a new transport layer**: replacing `portal.ts`'s `fetch` and the HTTP
     server with an iroh connection on both ends, plus key handling, reconnects and
     relay failure cases, all on the path the safety features depend on. Tailscale's
     security, NAT traversal and key rotation are already proven; ours wouldn't be.
   - **Revisit if** a native phone app ever happens (the native side can hole-punch
     directly, so relays become a fallback), or if Tailscale's account requirement
     turns out to be the thing that stops users. Pairing tokens and `EXPOSED` would
     carry over unchanged either way, since they sit above the transport.

5. **Keep fine-tuning the active arcs' look (owner's request, 2026-10-09).** v0.29.4
   smoothed the arcs in two ways: `heightFor` (`arcs.ts`) draws a smooth curve
   through the tier anchors instead of straight segments, and `ActiveArcs.svelte`
   blurs the drawn line, band and preview. The blur is measured in **time**, so the
   phone and the desktop look alike, and follows the nearest come-up or comedown:
   **30% of its length, kept between 10 and 25 minutes**. The owner picked this from
   previews over a flat 10px or 20px blur (20px dragged the phone's line off the
   baseline before the dose and washed out top-ups) and over an uncapped stage
   blur (LSD's 4-hour comedown ended about 90 minutes after the reference's).

   Still worth a look:
   - **A long come-up starts lifting at the dose.** LSD's hour-long come-up gets an
     18-minute blur, which reaches back before onset. Holding the line flat until
     onset would fix it, if it reads as wrong.
   - **Moment dots sit on the unsoftened height**, so one on a knee can float a few
     pixels off the line.
   - **The numbers (30%, 10 and 25 minutes)** were tuned on two doses: mushrooms
     (1.5 g, top-up 1 g at +1.5 h) and LSD (100 µg). Check them against real
     entries, short-acting substances and stacked redoses on both screens.

6. **Never Use Alone on the help screen (owner's request, 2026-12-03, shipped v0.38.0).** Add the
   Never Use Alone line to the resources in `crisis.rs`: a free, confidential,
   peer-led US line, open 24/7, at **800-484-3731** (alternate 877-696-1996). The
   operator stays on the phone while someone uses alone, and sends emergency
   services to their location if they stop responding. It isn't a crisis line,
   so it belongs in the full "Get help now" list (`all_resources`) and next to
   the trusted-people options, not in the medical-emergency list. Check the
   number against neverusealone.com before shipping, and keep the
   `crisis.rs` test that pins the list's order in step. Also worth a look while
   there: resources outside the US (Canada's National Overdose Response Service,
   for one), since every line on the help screen is American except 112.

7. ~~Offer Qwen3.6 35B-A3B Heretic as a Companion model (owner's request,
   2026-12-03).~~ Dropped with the Companion (2026-12-15).

---

## Companion design principles (peer-support model)

> **Historical.** The Companion was removed on 2026-12-15 (see the top of this
> file). Kept as a record of how it was designed, and in case a support feature
> is ever reconsidered.

The Companion is modeled on established **psychedelic peer-support** practice —
the **Zendo Project's Four Principles** and the **Fireside Project's**
non-directive, compassionate approach. It is a *peer sitter*, **not** a therapist,
guide, or medical authority, and it says so.

**The Four Principles (Zendo):**
1. **Create a safe space** — calm, warm, reassuring, non-judgmental.
2. **Sitting, not guiding** — follow the person's experience; don't steer,
   interpret, analyze, or impose an agenda.
3. **Talk through, not down** — stay present *with* difficult material instead of
   trying to shut it down or "rescue" the person; be a companion, not a fixer.
4. **Difficult is not the same as bad** — hard moments can be meaningful; don't
   pathologize them.

**Fireside-inspired stance:** meet people exactly where they are; empower their
own process; active, present listening; never medical or legal advice; fully
confidential and on-device.

**Session intake / check-in (before and at the start of a session):**
- *What kind of session are you planning?* — substance(s), rough dose, setting,
  solo or with others, intention (reuse journal data where it already exists).
- Experience level and any worries going in.
- **What kind of support do you want?** Offer concrete modes and let the user
  pick (and change anytime): *mostly just listen · help me stay grounded · talk
  me through the hard parts · stay quiet unless I reach out · gentle periodic
  check-ins · practical reminders (water, rest, breathing)*.
- Store the chosen support style and **honor it**; proactively re-offer to adjust
  ("want more space, or more check-ins?"). The user sets the tone; the Companion
  calibrates to it — consent-based support.

**Crisis guardrails — direct to real-world help (deterministic, not left to the
model's judgment):**
- The Companion is **not** an emergency service and must state that plainly. When
  red flags appear it **calmly directs to IRL help** rather than trying to manage
  the situation itself, and it never discourages seeking help or tries to talk
  someone out of calling for it.
- **Medical emergency signs → call emergency services (911 / local number):**
  unresponsiveness, seizures, chest pain, trouble breathing, dangerously high
  body temperature, signs of serotonin syndrome (see the interaction checker),
  relentless vomiting, or anything the interaction checker flags as dangerous.
  US Poison Control: **1-800-222-1222**.
- **Psychiatric emergency signs → get IRL help now:** suicidal or self-harm
  intent, intent to harm others, or acute distress that isn't easing. US Suicide
  & Crisis Lifeline: **988**. Encourage getting a trusted sober person present.
- **Non-emergency peer support:** **Fireside Project** psychedelic peer-support
  line — call/text **62-FIRESIDE (623-473-7433)** (US).
- **Implementation:** a **deterministic escalation layer** — symptom/intent
  detection (plus interaction-checker signals) that surfaces a persistent,
  unmissable **"Get help now"** banner with the right numbers, *independent of the
  model*. The live-session **panic button** opens the same always-available
  emergency-resources screen. Localize numbers where feasible (911 US, 112 EU,
  etc.). The model's system prompt reinforces the same escalation behavior but is
  never the sole safety net.

**Hard boundaries:** no medical or dosing prescriptions; never encourage (re)dosing;
no synthesis/sourcing help; always defer to trained humans for anything beyond
emotional presence.

## Cross-cutting constraints (read before building)

- **Data licensing** — **the project ships CC0 data only.** Both the dose reference and
  the RAG corpus come from **DoseWiki (CC0, public domain)**, bundled freely with a
  courtesy credit — no share-alike, no attribution obligation, nothing to keep separate.
  - ⛔ **PiHKAL / TiHKAL: closed, do not revisit.** Dropped 2026-07-12. Part 1 is
    all-rights-reserved; Part 2 is only reproducible non-commercially with notices
    attached, which would forfeit any future commercial-license path. Not worth it.
  - ⚠️ **"CC0" on a source is a claim, not a guarantee — check the records themselves.**
    DoseWiki declares its whole export CC0, yet its `subjective_effects` field ships a
    named-author attribution block crediting work forked from **CC BY-SA**
    PsychonautWiki. That field is **excluded** (see #1). The general rule this teaches:
    **an embedded attribution/author credit in supposedly-CC0 data is a red flag** —
    grep for one before ingesting any new field or source.
  - Any future **CC-BY-SA** source must ship as a separate, attributed, share-alike pack
    kept out of the PolyForm-licensed source — the bar for taking one on is now high,
    since nothing currently requires it.
- **Safety** — the model must **retrieve** dosage/interaction facts, never invent
  them; keep the interaction checker **deterministic**; harm-reduction framing
  (never encouragement, never synthesis/sourcing help); always surface emergency
  guidance.
- **Privacy** — everything stays on-device and offline; treat the journal as
  sensitive (encryption, no telemetry, no network lookups that leak what a user
  is researching).
  - **The phone portal (#3) does not change this default.** Field Notes remains
    **fully offline as it ships**: the portal is **opt-in and off by default**, and with
    the toggle off the app **opens no socket and makes no network connection at all** —
    the offline guarantee above holds exactly as written, unweakened. Enabling it is a
    **conscious, reversible choice by the user**, not a change to what the app is.
  - **When the user does enable it**, the invariant it must preserve is *"your data
    never reaches a third party"*: traffic goes **device-to-device on your own tailnet**
    — no server on the internet, no account, no relay that can read it, still **no
    telemetry**. Non-negotiables for that to hold: bind **`127.0.0.1` only** (never
    `0.0.0.0` — that would put the journal on whatever café LAN you're on), tailnet-only
    reach via `tailscale serve`, **token auth even on the tailnet**, and **never served
    while the DB is locked**. If a future change can't hold all of those, it doesn't
    ship — but the thing being protected is the *opted-in* state, not the default, which
    stays offline regardless.

## Suggested next increment

**Current release: v0.27.0** (2026-10-07): tag someone else on your server in a dose, and name suggestions as you type. v0.26.1: a kratom-specific spacing note in Stats. v0.26.0: choose Talk or Stats for the phone's last nav button. v0.25.0: dose-aware Stats (below). v0.24.0: tap a chart in Stats to see its experiences. v0.22.2: share an entry as a PDF. v0.22.1: phone settings for the owner, street names saved as the substance, and write-ups asked for by kind. v0.22.0 made the phone work offline (Phase 3b, below).

### Dose-aware Stats: shipped in v0.25.0 (owner's discussion, 2026-10-05)

**Why.** Stats mostly counts every dose the same: 25 µg and 100 µg of LSD, 2 mg
and 30 mg of amphetamine. Only two places use the amount: the dose-over-time
chart (reference bands, `UsageStats.svelte`) and Trends' "amount per experience"
(`Trends.svelte`). How often, the calendar, time between, combinations,
redosing, families and time of day don't. Also, `stats::unit_eq` only treats µg
spellings as one unit, so **600 mg and 5 g of kratom are two separate series**, and
reference bands vanish when the logged unit differs from DoseWiki's (kratom is
in g there).

**The rule everything below follows: routine changes how a dose is shown, never
whether it's tracked.** Routine doses leave the *experience* views, but daily
totals, days per week, gradual increase, time of day and the combination
checker always include them. A habit that gets filed as routine by mistake must
still be visible. (Since v0.32.0, Trends leaves routine doses out entirely; the
dose chart is where they stay visible.)

#### Order of work

1. **Convert between mass units (µg, mg, g)** in series grouping and band
   matching. *Built 2026-10-05, released in v0.25.0:* `stats::in_unit` and
   `usual_mass_unit`; a substance's mass doses form one series in the unit
   logged most, each converted point keeps `logged_amount`/`logged_unit`
   (shown as "logged as 600 mg"), and reference bands convert into the
   series' unit. Plain arithmetic, so it keeps the "no invented numbers" rule.
   Tab, drop, hit, cap and other count units stay unconverted, as
   `different_units_are_never_merged` already requires.
2. **Mushroom form: fresh, dried, powdered or edible** (owner's decision,
   2026-10-05; see "Mushroom forms" below). Shipped early as a safety fix,
   before tiers. *Built 2026-10-05, released in v0.25.0:* `db::DoseDetail` (six
   `doses` columns: form, per_unit, per_unit_unit, unit_label, estimate,
   estimate_unit; flat on new doses, nested `detail` on edits so an older client
   keeps it), saved capsule kinds (`unit_kinds`), `stats::measure`, and
   `src/lib/dosedetail.ts` (the same rules for the forms, the inline dose label,
   the journal, PDF and phone queue) with `DoseDetailFields.svelte` in every dose
   form. The paste importer reads "2g fresh shrooms" and "3g kratom extract";
   the Companion's `log_dose` takes a `form`. Not covered yet: forms are matched
   by name (mushroom, shroom, truffle, kratom), not by catalogue entries marked
   as mushrooms; "Sync journal to server" copies each dose's own capsule amount
   but not the saved capsule kinds; the AI-read import ("import a trip report")
   doesn't look for forms.
3. **Time of day and sleep (version one).** Per substance, when doses are
   taken (`byHour` exists), with the hours before a usual bedtime shaded and
   "N of your doses were within X hours of bed." Use the reference's
   `half_life` where it exists: for stimulants the felt duration understates
   the effect on sleep (amphetamine's half-life runs about 10 to 12 hours, longer
   than it feels active). Say so when no half-life is known. Caffeine counts.
   **Bedtime (owner approved):** asked once, inline, the first
   time the view opens: a time, "It varies," or Skip. No assumed default
   (delayed sleep phase is common with ADHD, and shift work exists). Saved as
   a journal setting so the phone and computer agree, editable in Settings.
   "It varies" shows dose times and the half-life wording without bedtime
   shading. *Built 2026-10-05, released in v0.25.0:* `journal_settings` table
   (`bedtime`: "23:00", "varies", "skip"), `set_bedtime`, and `half_life` on
   each substance in `usage_stats` (`stats::half_life_hours` reads the
   reference's text, ignoring bracketed glosses). The time-of-day card asks once
   (time / It varies / Not now), marks bedtime, and counts doses within one
   half-life before it, using the **low end** of the range so it never
   overstates what's left; a dose exactly one half-life before counts. With a
   substance picked it shades those hours and gives the half-life, adding "often
   longer than it feels active" for stimulants; without, it lists the
   substances with doses near bedtime. Bedtime is changed from the card itself
   ("Change"), not from Settings. A dose taken after bedtime isn't counted: the
   app doesn't know when anyone actually slept.
4. **Routine and as-needed doses** (see below). *Built 2026-10-05, not yet
   released:* `kinds.rs` (the `substance_kinds` table, the groups, routine
   detection, the two questions and their answers), `kind_question`,
   `answer_kind_question` and `set_substance_kind`; `KindQuestion.svelte` after
   every dose form's receipt; `kind` on each substance in Stats. Routine
   detection allows the odd outlier: **at least 4 in 5** doses within 3 hours
   and a quarter of the amount (one late dose shouldn't hide a routine). The
   overview, families and Trends' "how often" and combinations count
   experiences only; a routine substance has no "how often" or "time between"
   trend but keeps its amount trends (since v0.32.0, no trends at all); an
   as-needed one keeps everything. A
   picked substance gets "How you take it" (any substance, by hand) and, when
   routine or as needed, days taken in the last 28 and the 28 before, usual
   time and amount. **Not built yet:** the dependence notes ("Patterns to watch,
   by group", including the as-needed drift note), which wait for the clinician
   review of their wording; "Sync journal to server" doesn't copy how
   substances are taken (each person's computer keeps its own).
5. **Dose tiers and automatic microdosing** (see below), once routine and
   as-needed doses are filtered out. *Tiers and microdosing built 2026-10-05,
   released in v0.25.0:* `stats::tier_of` gives every dose a tier against the
   ranges for its own route ("logged as a common dose"), the approved microdose
   cutoffs (`MICRODOSE`, mirrored in `dosedetail.ts`), "low dose" above a
   cutoff but below common, and the psilocybin scale for mg of psilocybin.
   Routine and as-needed doses get none. Stats: the dose table and details say
   the tier (or "above/below your usual" with no ranges); the calendar shades by
   the day's strongest dose and outlines microdose-only days, and names
   microdosing runs (3+ microdose days, gaps of 4 days or less); frequency
   shows microdose-only experiences lighter; "days since the last full dose";
   the computer's inline label says microdose and low dose. *Dose profiles
   built 2026-10-05, released in v0.25.0:* `field_notes_core::profiles` (kratom
   leaf by amount, DXM plateaus, diphenhydramine sleep-aid/deliriant, ketamine
   per route, alcohol in standard drinks), worked out for every dose read from
   the journal (`Dose.profile`, never stored) and shown beside it on both
   screens; given to the Companion with each dose. `db::profile_context` adds
   to warnings, both an entry's own and the wider 12-hour check (whose doses
   now carry amount, unit and form): diphenhydramine's deliriant range and
   DXM's third plateau and up get a caution of their own; opioid-range kratom
   appends to its depressant/opioid warnings; stimulant-range kratom with a
   stimulant gets a note. Never removes or lowers anything. **The cautions'
   and notes' wording waits for the clinician review** with the dependence
   notes. The phone's offline checker doesn't add profile context yet.
6. **Optional morning "How did you sleep?" (1 to 5)**, only if version one gets
   used. Then show sleep after late-dose nights vs. other nights, with counts
   and no p-values. No streaks or guilt; it must be easy to skip. *Built
   2026-10-06, released in v0.25.0:* off until turned on from the time-of-day card
   ("Ask me each morning", needs a bedtime); `sleep_log` (one 1-to-5 rating
   per night, keyed by the evening's date) and the `sleep_checkin` setting;
   `SleepCheckin.svelte` on the phone's Today and the computer's Journal,
   4am to 2pm, until answered or skipped (Skip is per device, that morning
   only). Stats compares rated nights in range after a dose within its
   half-life (low end) of bedtime against the rest, every substance counted,
   once there are 3 of each; averages and counts only.

#### Routine and as-needed doses

Three kinds of dose: **experience** (the default), **routine** (regular, e.g. a
daily prescription) and **as needed** (the owner's suggestion, 2026-10-05: PRN,
shown as "As needed" in the app, never "PRN"). All three follow the rule above:
the kind changes where a dose is shown, never whether it's tracked.

**As needed** fits what routine detection can't catch: lorazepam for panic,
zolpidem on bad nights, kratom for pain. It's irregular by nature, so no
pattern reveals it, and it isn't an "experience" either.
- **Asked, once, on the second logged dose** of a benzo, Z-drug, gabapentin,
  pregabalin or kratom: *"How do you take this?"* As needed (for anxiety,
  sleep, pain…) / Regularly / Neither. Any other substance can be marked from
  its Stats page. Never asked for alcohol, GHB/GBL/1,4-B, phenibut or opioids
  (manual only; owner's decision for opioids, 2026-10-05).
- **As-needed doses get their own small view**: how often, and the amount per
  dose over time. They get no tier.
- **The signal to watch is drift**: as-needed use creeping toward daily is
  exactly how benzo dependence tends to start, so the benzo/Z-drug rule
  (near-daily beyond about 3 to 4 weeks) applies to as-needed doses too. E.g.
  *"You've taken lorazepam on 22 of the last 28 days. Taken most days for weeks,
  the body can come to rely on it; if you change how you take it, a gradual
  taper is safer than stopping."*

**Routine:**

- **Detected, then the user is asked.** No tagging up front. Suggest routine
  only when: the same substance on 5+ of the last 7 to 10 days, amounts within
  about 25%, times within about 3 hours, logged as plain doses (not inside an
  experience with an intention or rating).
- **Wording:** learning their routine, not noticing a habit. E.g. *"You take
  Adderall around 8am most days. Should Field Notes treat it as part of your
  routine? Routine doses stay in your journal and in combination checks, but
  don't count toward experience stats."* Yes / No / Not now. **A "No" sticks:**
  ask again only if the pattern clearly changes, at most once a month.
- **Routine doses get no tier.** DoseWiki's bands are recreational: oral
  methylphenidate's threshold is 20 mg, so a typical prescribed 10 mg would
  read "below threshold."
- **Never suggested by pattern** (the user can still mark them routine, e.g.
  prescribed clonazepam, methadone or buprenorphine, medical cannabis; benzos,
  Z-drugs, gabapentinoids and kratom also get the as-needed question above):
  GHB, GBL, 1,4-B, alcohol, benzodiazepines, Z-drugs, gabapentin, pregabalin,
  phenibut, opioids, kratom. Use an explicit name list, not `psychoactive_class`
  (DoseWiki calls zolpidem an "Atypical Hallucinogen").
- **Later, maybe:** a standing list of medications that doesn't need logging
  each day, which would make combination checks more reliable. Start with
  "logged, filed differently."

#### Patterns to watch, by group

A single "used most days" trigger is too blunt: it would nag a once-nightly
oxybate-style GHB user and could miss an evening heavy drinker. Each group gets
its own signal. A note appears **once** when the pattern first shows up, is easy
to dismiss, and then lives on the substance's Stats page. Wording is factual and
never marks anything as a concern; the useful fact is usually about stopping
safely.

| Group | Watch | Not enough on its own | Note says |
|---|---|---|---|
| GHB, GBL, 1,4-B | Short gaps between doses repeated through the day, overnight or on-waking doses, doses per day rising | One dose a day (half-life under an hour; nightly sodium oxybate rarely leads to meaningful withdrawal) | Round-the-clock dosing builds dependence fast; stopping suddenly can be dangerous; taper with support |
| Alcohol | Daily total in standard drinks, consecutive heavy days, drinking soon after waking (also an early sign of withdrawal) | Drinking every day at low amounts | Withdrawal can start 6 to 24 hours after the last drink, so a gap between drinking sessions doesn't protect; seizure risk; taper with support. **No sex-based limits** (NIAAA-style limits fit trans users and people on HRT poorly) |
| Benzodiazepines, Z-drugs | Near-daily use beyond about 3 to 4 weeks; nightly dose rising | One to two weeks at a low or normal dose | After longer use, tapering is safer than stopping suddenly. Long half-life (diazepam, clonazepam) means more continuous exposure but a gentler, built-in taper when stopping; short half-life (alprazolam, triazolam) means sharper rebound |
| Gabapentin, pregabalin, phenibut | As for benzos | Occasional use | Dependence is real and withdrawal seizures are possible |
| Kratom | Daily total, gradual increase | Occasional use | Withdrawal is mostly opioid-like and rarely dangerous; worded differently from GHB/alcohol. Many people use it daily on purpose |
| Cannabis | Daily total only | Daily use at a steady amount | No withdrawal note |
| Stimulants | Gradual increase, late-day doses (sleep) | A steady daily dose | Street amphetamine at 8am looks the same as a prescription; don't try to tell them apart |

**Rebound note after short sleeping-pill courses**, probably the most useful
message here: *"After a week or two of a sleeping pill, a few rough nights once
you stop are common. That's rebound, and it usually passes within a few days.
It isn't a sign you need it."* People reading rebound as need is one way short
courses become long ones.

**Dose is a trend in the person's own numbers** ("your nightly dose has doubled
since March"), never converted between substances. Diazepam-equivalence tables
disagree too much, especially for alprazolam and clonazepam.

Reference coverage (checked 2026-10-05): `half_life` is on 92 of 763 routes, but
it's present for every benzo, Z-drug and gabapentinoid checked (alprazolam,
clonazepam, diazepam, lorazepam, triazolam, zolpidem, zopiclone, eszopiclone,
gabapentin, pregabalin, phenibut, 1,4-B). **GHB and GBL have none**, so their
note can't depend on it. The figures are for the parent drug only (diazepam's
30 to 56 hours leaves out its longer-lived metabolite) and lorazepam's "~8
hours" is at the low end, so use half-life to choose wording, not to compute
anything.

#### Tiers and microdosing

- **Tier per dose** (threshold / light / common / strong / heavy) from the
  substance's own bands, computed in `stats.rs`. It's one scale across
  substances for the calendar (shade by tier) and frequency (microdose vs. full
  dose). Say "logged as a strong dose," never "you took a strong dose":
  blotter strength, mushroom potency (several-fold between batches) and kratom
  alkaloid content are all uncertain, and the bands are community-sourced, not
  clinical. Where there are no bands, compare to the person's usual amount.
- **No cross-substance equivalents, no combined "psychedelic load," and no
  tolerance meter with a percentage.**
- **Microdosing is decided automatically, and only for psychedelics**
  (owner's decision, 2026-10-05). Elsewhere a low dose is just a low dose. A
  dose at or under its cutoff is labelled a microdose; low doses two or more
  times a week (e.g. Fadiman, Stamets) show as one microdosing period on the
  calendar. Above the cutoff but within the light band reads "low dose."

**Microdose cutoffs (proposed 2026-10-05, approved by the owner with mescaline
changed to 30 mg).** These are Field Notes' own curated numbers, a new kind of shipped
data next to DoseWiki's, so the app says so wherever they show: "Field Notes'
microdose cutoff, based on published microdosing studies and common practice."
Oral or sublingual unless noted. DoseWiki threshold and light band for comparison.

| Substance | Microdose at or under | DoseWiki threshold · light | Basis |
|---|---|---|---|
| LSD | 20 µg | 10 · 10 to 50 µg | Lab microdosing studies use 5 to 20 µg (Hutten et al. 2020; Family et al. 2020); 26 µg was noticeable (Bershad et al. 2019) |
| 1P-LSD, 1cP-LSD | 20 µg | 15 · 15 to 50 µg | Treated as roughly equal to LSD by weight |
| ALD-52 | 20 µg | 30 · 25 to 75 µg | As for LSD |
| AL-LAD | 30 µg | 20 · 20 to 75 µg | Weaker than LSD by weight |
| Psilocybin mushrooms, dried or powdered | 0.2 g (0.3 g until 2026-12-12) | 0.25 · 0.25 to 1 g | 2 mg psilocybin at about 1%; low-dose trials used 0.1 to 0.2 g dried; 0.5 g (Cavanna et al. 2022) is closer to a low dose |
| Psilocybin mushrooms, fresh | 2 g (3 g until 2026-12-12) | (dried band × 10, approximate) | Fresh is about 90% water |
| 4-AcO-DMT | 2 mg (3 mg until 2026-12-12) | 5 · 5 to 15 mg | Roughly as potent as psilocybin by weight, so it follows psilocybin's 2 mg line |
| 4-HO-MET | 2 mg | 2 · 10 mg (data look inconsistent) | At threshold |
| Mescaline | 50 mg (owner's figure; was 30 mg until 2026-12-01) | 100 · 100 to 200 mg | Salt form (HCl, sulfate, freebase) changes this, so say "logged as". Cactus (San Pedro, peyote) uses this cutoff and Mescaline's ranges for its mescaline estimate, never for its weight |
| 2C-B | 3 mg | 2 · 2 to 15 mg | Low end; 5 to 10 mg is a "museum dose" for many |
| Any other psychedelic with bands | its threshold | | Fallback |

**Psilocybin lowered to 2 mg, mushrooms to 0.2 g (owner's decision,
2026-12-12).** The owner judged 2.4 mg (165 mg of dried natalensis) and 0.3 g
of mushrooms more than a microdose. The evidence agrees that 3 mg sits at or
above where effects are felt: in a single-ascending-dose study of pure
psilocybin (Levy-Cooperman et al., medRxiv 2026, doi
10.64898/2026.07.16.26358273; n = 6 per dose, sponsor-funded, registered after
the fact, not peer-reviewed), subjective effects were distinguishable from
placebo from 2.5 mg and the first perceptual effects appeared at 3.5 mg.
PSYCHED-PAL (palliative, open-label) called 3 mg a microdose with no
psychedelic experiences, noting Griffiths et al.'s concern that it could
produce them. 2 mg rather than 2.5 leaves room for mushroom estimates' spread
(roughly ±40%). So the psilocybin scale reads microdose up to 2 mg and low 2 to
10, `MICRODOSE` has psilocybin 2 mg and mushrooms 0.2 g (2 mg at about 1%),
and past doses in Stats read by the new line. 4-AcO-DMT moved to 2 mg with it
(owner's decision, same day).

**By mushroom strain (owner's request, 2026-12-12).** A mushroom dose whose
strain has a published average gets its own cutoff: the grams dried that hold
2 mg of psilocybin (Field Notes' psilocybin microdose), counting psilocin as
psilocybin (× 1.39), at the strongest average measured for it (plain cubensis:
the middle cultivar), rounded down to 0.01 g. It only ever lowers the 0.2 g,
which assumes about 1% (10 mg/g): one lab's weak batch is no reason to call
more a microdose. So natalensis (and NSS, ochraceocentrata) is up to 0.13 g,
Penis Envy 0.11 g, Mak IND 0.09 g, azurescens and zapotecorum 0.12 g; plain
cubensis (0.25 g at its middle cultivar) stays at 0.2 g. `strainMicroCutoff` in `potency.ts` works
it out; `STRAIN_MICRODOSE` in `stats.rs` is its copy for Stats, checked by
`npm test`. The dose form says the strain's cutoff under its strain.

**Never labelled microdoses**, whatever the amount: DMT and ayahuasca (not dosed
that way; ayahuasca strength varies too much and it has no bands), ibogaine
(cardiac risk at any dose, logged in mg/kg), NBOMes (tiny safety margin, often
sold as LSD), DOx compounds (very long-lasting, potent), LSA (seeds, too
variable). Truffles aren't in the reference, so there's no automatic cutoff
unless the owner adds one.

#### Natural product potency (owner-approved 2026-12-01, shipped v0.37.0)

What Field Notes assumes is in plant material when a dose has no estimate of its
own, and the published range around it. `POTENCY` in `src/lib/dosedetail.ts` and
`stats.rs` (a test checks they agree). An assumed amount is always "about", says
"at a typical X%", and the dose form shows the range it could be. It is labelled
like the person's own estimate (owner's choice): a microdose at a typical
strength is called a microdose, though a strong batch could make it more.

| Material | Assumed | Published range | Source and caveats |
|---|---|---|---|
| San Pedro and other torch cacti, dried or powder | 1% mescaline | 0.05 to 4.7% | Ogunbodede et al. 2010, J. Ethnopharmacol. 131:356 (14 taxa/cultivars, HPLC). E. pachanoi alone: 0.33 to 2.4% in older reports, 0.4 to 4.7% in later ones; a 2025 UHPLC-MS/MS paper (ScienceDirect S2468170925000219) measured its predominant cultivar at about 0.5%. No published mean; 1% sits mid-range. Figures here are from abstracts and secondary summaries: the full papers weren't reachable when this was written |
| Peyote, dried | 3% mescaline | 1 to 6% | Commonly cited 3 to 6% dried (Drugs.com), but Crosby and McLaughlin 1973 found whole plants rarely over 1%, and Klein et al. 2015 (Haseltonia 20) found crown far higher than stem or root. Weaker evidence than San Pedro's |
| Cactus, fresh | none | | Mostly water, by a varying amount: no assumption, only the person's estimate |
| Psilocybin truffles, fresh (not said = fresh) | 0.1% psilocybin | 0.06 to 0.17% | Pellegrini et al. 2013, Drug Test. Anal. (LC-MS/MS; psilocybin only, no psilocin) |
| Psilocybin truffles, dried | 0.5% psilocybin | 0.31 to 0.68% | One analysis cited on Wikipedia, depending on the growth medium; unverified |

Truffles go on the psilocybin scale (microdose up to 2 mg; 3 mg until 2026-12-12). They were an alias
of Psilocybin Mushrooms in DoseWiki, so 15 g of fresh truffles read as 15 g of
dried mushroom; they're their own entry now (`DROP_ALIASES`, `EXTRA_SUBSTANCES`).
Doses saved under "Psilocybin Mushrooms" before then stay there.

**Information only** (in the reference note, no conversion, because their dose
ranges are already in grams of the plant): psilocybin mushrooms (dried P.
cubensis about 0.9 to 1.4% psilocybin and psilocin across five strains, LC-MS/MS
2024; up to a quarter between single mushrooms of one strain, J. Fungi 2026),
kratom leaf (0.75 to 2.7% mitragynine by dry weight, a Thai field study), salvia
leaf (0.09 to 0.37% salvinorin A, average 0.25%, 20 plants).

#### Mushroom potency reference (owner's request, 2026-12-12, shipped v0.40.0)

How much psilocybin dried mushrooms have been measured to hold, by species and
by P. cubensis cultivar: `POTENCY_ROWS` in `src/lib/potency.ts`, drawn by
`MushroomPotency.svelte` with the dose reference for psilocybin mushrooms
(Check → Look up on the phone, the reference entry on the computer), and a
note under a mushroom dose's strain when it has been measured. The note works
out what the dose's dried grams would hold (`potencyEstimate`; fresh at a tenth,
capsules at their weight each, an edible at its estimate in grams): psilocybin
and psilocin, and their total counted as psilocybin (psilocin × 1.39, by molar
mass) when one source gives both averages. A mean ± SD row gives its mean only,
since pooled powder from one grow is far narrower than batches differ; several
sources give lowest to highest across them. Truffles get neither (their strain
names, such as "Mexicana", aren't the mushroom species). A strain measured
stronger than usual also lowers its microdose cutoff ("By mushroom strain"
under Microdose cutoffs), the one place potency changes how a dose is read.

"Natalensis", "NSS", "Natal Super Strength" and "ochraceocentrata" all read
Windsor's natalensis row, with a note (`identityNote`), from Bradshaw et al.
2026 (Proc. R. Soc. B 293:20252270; read in full from the owner's copy).
P. ochraceocentrata is a cryptic species, the closest wild relative of P.
cubensis; the P. natalensis holotype sits elsewhere (beside P. chuxiongensis
and P. maluti) and matched no public sequence. The NSS sequence didn't match
the natalensis type, and four of five public "natalensis" sequences clustered
with ochraceocentrata. The paper tells ochraceocentrata from cubensis by DNA
and capitate cheilocystidia, gives nothing that tells it from natalensis by
eye, and measured no psilocybin (the gene cluster is present). Windsor's
samples were DNA-identified before the type was sequenced, against those
public sequences, and had "yellow center" caps (ochraceocentrata: ochre
centre, pale yellow margin), so they likely are ochraceocentrata. Their
spores (9 to 10 × 5.5 to 6 µm) are smaller than both types', so spores settle
nothing.

**Shown as "Natalensis" (owner's decision, 2026-12-12).** The row, the
suggestions and Stats call it "Natalensis", a trade name like Golden Teacher,
with "probably P. ochraceocentrata" under it (`aka`), rather than the binomial
the paper puts in doubt. Not "ochraceocentrata" either: no one's batch is
known without a DNA test, and the label should match the bag the figures were
measured on. Stats counts every name of a measured strain as one
(`strainGroup`: natalensis, NSS, Natal Super Strength and ochraceocentrata;
PE and Penis Envy), shown as the name written most, so whoever writes "NSS"
sees NSS. If DNA-checked true P. natalensis is ever sold, it needs a row of
its own (no psilocybin figures exist for it).

A dose that says only "cubensis" reads as `CUBENSIS_TYPICAL`: the middle of
Sharchaton's 14 cultivars (7.3 mg/g psilocybin, half of them 5.1 to 11.5),
not lowest to highest across both studies (0.65 to 19.6, owner: "isn't
helpful at all"). Wild collections stay in the chart.

**Reference only otherwise**: it
never changes how a dose is read (a strain is a note; mushroom doses stay in
grams against the gram ranges). Units are mg per gram dry weight (10 mg/g is
1%). One row per source, so a species measured twice shows twice.

| Source | What it gives | Caveats |
|---|---|---|
| Sharchaton et al. 2026, J. Fungi 12:486 (Table 1, Table 2) | 14 cubensis cultivars, mean ± SD; single-mushroom CV 13 to 23% | One lab, one grow each, HPLC; freeze-dried |
| Windsor et al. 2025, J. AOAC Int. qsaf007 (Table 3) | Six cultivated species incl. P. natalensis, range and mean | One commercial lab, HPTLC (less specific than MS); freezing before drying cut psilocybin drastically |
| Gotvaldová et al. 2022, IJMS 23:14068 (Table 1) | Mostly wild collections of many species, range | Dried ≤40 °C and stored before analysis, sometimes long; UHPLC-MS/MS |
| Goff et al. 2024, Anal. Chim. Acta 1288:342161 | Five cubensis cultivars, mean ± SD | Read from Kurzbaum et al. 2025's table, not the paper |
| Bigwood & Beug 1982, J. Ethnopharmacol. 5:287 | Ecuadorian and Amazon cubensis across flushes | Read from Kurzbaum et al. 2025's table, not the paper |

All read in full on 2026-12-12. Left out for want of a source read in full:
Panaeolus cyanescens, Golden Teacher on its own (only measured crossed with
Jack Frost), Gartz's 1995 P. natalensis figures (0.46 to 0.60% in a search
summary). Erowid's reproduction of Stamets's table and Oxford Academic refuse
automated reads, so they weren't used. Truffles keep their own `POTENCY`.

#### A more even dose, and storage (owner's request, 2026-12-12, shipped v0.40.0)

Under the potency chart, two short sections (`MushroomPotency.svelte`), and a
one-line note in a mushroom dose form (`handlingNote` in `potency.ts`), each
with its own "Got it" kept in localStorage (`fn.powderNoteSeen`,
`fn.smallDoseNoteSeen`), like the edibles warning:

- **Powdered:** a well-mixed powder makes doses more alike, but ground
  mushrooms weaken fast, so a freshly ground batch can be stronger than old
  powder at the same weight.
- **Dried (or not said) under 0.5 g:** one piece can be mostly cap or stem;
  grinding and mixing evens doses out.

Source: Gotvaldová et al. 2021, Drug Test. Anal. 13:439 (`STORAGE_STUDY`,
read in full from the owner's copy). One lab-grown cubensis batch. Stems held
about half the psilocybin of caps (0.47 vs 0.88 wt.%, n=6, not significant);
fresh pieces frozen at -80 °C lost 94%; dried powder in zip bags lost about
half its psilocybin within a month under every condition (1.51 to 0.85 wt.%
dark at 20 °C, the least; 0.72 in the light), then changed little to 15
months; fridge and freezers didn't help. No whole dried mushrooms were stored
alongside, so it doesn't show whole keeps better; the authors put the loss
down to grinding breaking the cells and suggest an inert gas. The abstract's
"lowest decay... in dried biomass stored in the dark at room temperature" is
the best of the powder arms, not powder against whole. So the app says: dry (a desiccant helps; untested, but psilocybin breaks down in
water), dark, airtight, room temperature; don't freeze fresh; keep whole and
grind close to use. Not in Stats.

#### Microdoses in Stats (owner's request, 2026-12-01, shipped v0.37.0)

With microdoses in view, Stats gives them apart from full doses: the experiences
tile splits into full-dose experiences and microdoses, spacing is measured
between full doses only (the tolerance and integration guidance is about them)
with the microdoses' own rhythm said beside it, and a family's substance bars
show their microdoses fainter. A card counts microdoses over the last 30 days,
90 days and year together, whatever range is picked (`microdoseCounts` in
stats.ts; it fetches the last year once more when the range is shorter).
Already there: fainter frequency bars, outlined calendar days, and microdosing
periods.

#### Mushroom forms (owner's decision, 2026-10-05)

A **form** on mushroom doses: **fresh, dried, powdered or edible**. Stored as a
new nullable `doses.form` column (`db.rs` migration), shown only for psilocybin
mushrooms and catalogue entries the user marks as mushrooms or truffles. It
touches the dose forms on desktop and phone, the offline outbox, `quickLog`,
the paste importer ("2g fresh", "dried"), the companion's `log_dose` tool, the
PDF and the Obsidian export. Unset reads as dried, which is how most people
mean a plain weight.

| Form | Compared to the bands as | Notes |
|---|---|---|
| Dried | As logged | |
| Powdered | As logged | Same strength per gram; mixing evens out batch variation. Capsules: see "Capsules and other counted units" below |
| Fresh | Weight ÷ 10, shown as "about 0.3 g dried" | Water content varies (roughly 85 to 92%), so always "about." Fresh weights read on a dried scale lead to taking far more than intended, which is the main safety reason for this |
| Edible (chocolate, gummies, tea) | Optional estimate, in the person's choice of **grams of dried mushroom** or **mg of psilocybin** (owner's decision), each against its own scale; never converted between them. "Don't know" means no tier | Once, factual: shop-bought "mushroom" edibles often aren't what the label says. Some contain Amanita muscaria (muscimol, a different drug with different interactions) or unlisted compounds; in 2024 one brand was recalled after illnesses and hospitalizations |
- Spacing notes (`stats::SPACING_NOTE`) assume full doses: add "since your last
  full dose" next to "since any dose."

**Pure psilocybin (mg).** The reference has no psilocybin entry (only
mushrooms and psilocin), so mg of psilocybin from an edible estimate, or from
a trial or clinic, needs Field Notes' own scale. Approved by the owner
2026-10-05, from the clinical literature: microdose up to 3 mg (2 mg since
2026-12-12, see "Microdose cutoffs"); low 3 (now 2) to 10 mg; moderate
10 to 20 mg; high 20 to 30 mg (25 mg is the usual trial dose, and Goodwin et
al. 2022 compared 1, 10 and 25 mg); very high over 30 mg. No mg-to-grams
conversion: psilocybin content of dried mushrooms varies too much (roughly
0.2 to 2% by weight across studies) for it to mean anything.

#### Capsules and other counted units (owner's request, 2026-10-05)

People do keep capsules with different amounts: a home-filled size 00 can hold
around 0.4 to 0.5 g of powder, smaller sizes and commercial microdose capsules
much less, and two batches filled weeks apart can differ. So:

- **Named capsule kinds per substance**, e.g. "Microdose caps, 0.15 g" and
  "00 caps, 0.45 g." When logging capsules, pick a kind (last used is the
  default), add one, or choose "Not sure," which logs the count without a tier.
- **The dose stores the amount per capsule at the time it was logged**
  (`doses.per_unit` and its unit, plus the kind's name). Editing or deleting a
  kind later never changes past doses.
- **Two kinds at once are two doses** (1 of A plus 2 of B), so totals stay right.
- The same mechanism serves any counted unit with a known amount: kratom
  capsules, gummies, chocolate squares. Pressed pills can use it too, always
  as "logged as," since what a pill claims and what it holds can differ.

#### Dose-dependent effects ("smart about dosage")

Some substances do different things at different amounts. The reference's
prose says so for kratom ("a stimulant at lower doses ... opioid-like depressant
effects at higher doses") but gives no figure for where the switch happens, so
this is **Field Notes' own curated table**, small, cited, and owner-reviewed,
like the microdose cutoffs. A **dose profile** gives each amount range a short
description.

Where profiles are used:
- **On the dose**, e.g. "Logged as 2 g of kratom leaf. At this amount kratom
  usually feels more stimulating than sedating."
- **The combination checker gets context added, never taken away.** In the
  opioid-like range, kratom with alcohol, benzos or other depressants gets the
  stronger respiratory wording; in the stimulant range, kratom with stimulants
  gets a note. A low dose never downgrades a warning, and the checker stays
  deterministic.
- **The companion and live session** read the profile, e.g. which DXM plateau
  the dose falls in, or that a diphenhydramine dose is in the deliriant range.
- **Stats don't move doses between families.** Kratom stays in its families,
  and the profile is a label. Dependence patterns (daily total, gradual
  increase) count every dose whatever its profile.

First entries (approved by the owner 2026-10-05):

| Substance | Profile | Notes |
|---|---|---|
| Kratom (leaf powder only) | Under about 3 g: more stimulating · about 3 to 5 g: mixed · over about 5 g: more opioid-like and sedating | The commonly cited split is about 1 to 5 g vs. 5 to 15 g (e.g. Prozialeck et al. 2012); DoseWiki already calls 3 to 6 g "strong." Product strength and the person both shift it |
| DXM | Plateaus 1 to 4, mapped to the reference's bands | Long-established community framework; the 3rd and 4th plateaus matter for safety |
| Diphenhydramine | Sleep-aid range vs. deliriant range | The deliriant range carries seizure and heart-rhythm risk: a safety note, not just a label |
| Ketamine | Below dissociative vs. dissociative ("hole") range | Route matters a lot; per route |

**Forms beyond mushrooms.** The `doses.form` column should take a list of forms
per substance, not just mushrooms. **Kratom: leaf powder, extract, or 7-OH
product.** Concentrated 7-hydroxymitragynine products are far stronger per gram
and act like an opioid at any amount (the FDA recommended scheduling 7-OH in
2025). The reference has no 7-OH entry, so a 7-OH product gets no leaf profile
and no tier, and gets opioid wording in the checker.

#### Still open

- Settled 2026-10-05 (owner approved): microdose cutoffs (mescaline 30 mg,
  raised to 50 mg by the owner 2026-12-01, shipped v0.37.0);
  opioids marked as needed manually only, never asked; bedtime asked once and
  saved as a setting; the psilocybin mg scale; the five first dose profiles
  (kratom, DXM, diphenhydramine, ketamine, alcohol) with the kratom ranges as
  proposed. Alcohol's profile was dropped 2026-10-07 (owner).
- **Reviewed 2026-10-06** (the owner's "wording for clinical review" packet):
  dependence notes built in `patterns.rs` with the reviewed triggers (GHB group
  doses 4 hours apart or less for more than a day, or 21+ of 28 days; alcohol
  5+ drinks on 4 of 7 days, 3 heavy days in a row, or drinks 4 to 10am on 3 of
  14 days; benzodiazepines and Z-drugs 20+ of 28 days or the daily amount up by
  half; gabapentinoids and phenibut 20+ of 28; kratom most days with the amount
  up a quarter, or extract/7-OH most days; as needed 20+ of 28; the rebound note
  after a week or more of nightly use then a night off). Each shows once after
  logging, then stays on the substance's Stats page. DMT, ayahuasca and ibogaine
  can be microdosed; ibogaine carries a cardiac caution at every dose. The
  kratom-with-stimulants note says some people find it takes the edge off.
- **Every note's final wording gets a check from someone with addiction
  medicine or psychiatry experience before it ships.** The thresholds above
  (2 to 4 weeks, 5 of 7 days, about 25%) are reasonable anchors, not measured
  cutoffs, and published thresholds come from treatment populations, not
  journal users.

### Dose reference review (owner's request, 2026-10-05)

A review of the bundled DoseWiki snapshot (577 substances, 2026-07-08) found two
kinds of problem: entries that are wrong, and entries malformed in a way the app
read wrongly without saying so. The second kind was worse, since the app showed a
confident label. **Owner's decision:** the reference becomes our own, "the Field
Notes dose reference, based on DoseWiki with substantial revisions". Erowid is
the preferred source for replacement figures, then drug labels and peer-reviewed
literature. PsychonautWiki and TripSit are a cross-check only (CC BY-SA).

**Step 1, done (structural fixes on load, `pw.rs`).** Every change is logged to
`data/dosewiki/REVISIONS.txt` (regenerate with
`cargo test -p field_notes_core write_revision_log -- --ignored`), so a refresh
gets the same treatment and shows what changed.
- **Mixed units within a route** (8 entries): the app read every band in one
  unit, so psilocin's "heavy 5 g" read as 5 mg and a 10 mg dose showed "heavy";
  butyrfentanyl's strong/heavy (mg) read as µg. Bands are now converted to the
  route's majority unit. A band in a unit that can't convert (Alcohol's US
  "drinks" among UK units) is dropped, and so is a converted band more than 10x
  off the rest (psilocin's gram figures were psilocybin mushroom figures).
- **Bands out of order** (14 inverted): the classifier reads from heavy down, so
  an inverted band mislabels doses. The longest rising run of tiers is kept and
  the rest dropped (MDAI, 6-APDB, 5-MAPB, ALD-52, 5-MeO-DiBF, Meclofenoxate).
  Overlaps that still rise (oxycodone "moderate 5–5 mg", heroin smoked heavy
  inside strong, ketamine's routes, DXM) are left for step 2.
- **Route names** match the dose form: smoked/inhaled → vaporized, I.M. /
  intramuscular → IM, intravenous → IV. Duplicates after renaming are dropped,
  first kept (DMT, 5-MeO-DMT, 5-MeO-MiPT, DPT, Kanna, N-Ethylhexedrone, DET,
  5-MeO-DALT). The dose form no longer falls back to the first route when the
  logged one isn't listed (ketamine IM was being classified against
  insufflated), and the combo checker's IM lookup finds IM before IV.
- **Impossible durations:** a stage longer than the total is dropped (buspirone
  peak "40–90 hours", nicotine buccal offset).
- In-app credit, NOTICE and READMEs now say "based on DoseWiki with substantial
  revisions". The prose corpus is still credited as DoseWiki's, as written.

**Step 2, to do (replacement figures, `ROUTE_OVERRIDES`).** Erowid first. Each
override carries a `dose_note` naming its sources.
**Owner's decisions (2026-10-07):** Erowid wins by default where sources
disagree, but each disagreement goes to the owner first (e.g. DMT smoked: Erowid
20–40 mg common vs TIHKAL 60–100 mg). Opioid bands assume no tolerance. No
figure ships until it has been read on its source page; search excerpts don't
count. A research pass found candidate figures, but erowid.org refuses the
web-fetch tool (403), so the Erowid figures are still unverified. Verified so
far, from labels and PMC: buspirone Tmax 40–90 min (label); esketamine 56/84 mg,
Tmax 20–40 min, at least 2 h observation (Spravato); ketamine anaesthetic IV
1–4.5 mg/kg, IM 6.5–13 mg/kg (Ketalar); oxycodone opioid-naive start 5–15 mg
every 4–6 h (Roxicodone); trial doses 22 or 30 mg/70 kg (Griffiths 2016) and
0.3 mg/kg (Ross 2016).
- **DMT:** oral route listed as active by itself (onset "15–60 seconds"); it isn't
  without an MAOI. Vaporized and Inhaled disagreed (the first was kept).
- **Ketamine:** oral timings look like injection figures (onset 1–3 min, total
  1–2 h); insufflated peak 45–90 min / offset 3–6 h, no total; overlapping bands
  on every route.
- **Psilocin:** after step 1 it has light–strong only; needs threshold and heavy.
- **Oxycodone:** oral "moderate 5–5 mg"; IV peak 3–5 h.
- **Heroin:** insufflated onset "10–60 s"; IV peak 1–4 h; IV/oral missing light.
- **Butyrfentanyl:** units now consistent, figures still unverified.
- **Buspirone:** real peak/Tmax from the label.
- **Dextromethorphan:** plateau-based ranges, overlapping moderate/strong.
- **Alcohol:** the existing drinks/units item (above).

**Step 2, shipped (2026-10-16): Erowid figures, checked against saved pages.**
Hermes saved Erowid's pages on 2026-10-07 (`data/sources/erowid/`, with a
manifest of URLs, times and hashes); every figure below was read off those
copies. `ROUTE_PATCHES` in `pw.rs` can now replace one route, its bands or its
timings, or drop it, keeping the rest of DoseWiki's entry. Owner's calls:
- **DMT:** Erowid's smoked bands (threshold 2, light 10–20, common 20–40, strong
  40–60 mg; no heavy band) and timings; oral route removed (Erowid: inactive or
  weakly active without an MAOI). Insufflated and IV stay DoseWiki's
  (no Erowid table). The "IM 30 mg / 50–70 mg" research figure was not on Erowid's
  page (Info #2 is an archived user FAQ), so IM isn't added.
- **Ketamine:** Erowid's oral bands (40 / 50–100 / 75–300 / 200–450 / K-hole 500+
  mg) and oral and insufflated timings. Heavy is shown as Erowid's K-hole range
  (owner: yes). Insufflated, rectal and IM bands already matched Erowid.
- **Heroin:** DoseWiki's bands kept (finer, so "strong" flags earlier; owner's
  call). Oral corrected to Erowid's 50–70 mg common (no tolerance): DoseWiki made
  30 mg oral "heavy". Timings from Erowid on every route; the wrong IV peak is gone.
- **Mushrooms:** Erowid's timings (doses already matched).
- **DXM:** Erowid's bands (heavy 600–1500 mg), and its 2,500–20,000 mg
  risk-of-death range in the note.

**Also shipped (owner: "use Erowid", 2026-10-16):**
- Ketamine IM and rectal timings from Erowid. DoseWiki's were each other's.
- DXM total 4–8 h (HBr); the note gives 6–12 h for extended-release. DoseWiki's
  onset and peak are dropped, since they didn't fit inside Erowid's total.
- **Pure psilocybin** added as its own entry (`EXTRA_SUBSTANCES`), in mg, from
  Erowid's psilocybin page (3 / 4–8 / 6–20 / 20–40 / 35+ mg), sharing the
  mushrooms' interactions. The note gives verified trial doses (Griffiths 2016,
  Ross 2016).

**Oxycodone (owner: Erowid, 2026-10-16):** Erowid's oral (2.5–5 / 5–10 / 10–30
mg) and insufflated (2.5–5 / 5–10 mg) bands and timings, no tolerance. Unlike
heroin, Erowid's bands flag "strong" earlier than DoseWiki's (20 mg oral and 12
mg snorted were "common"), and fit the Roxicodone label's 5–15 mg opioid-naive
start. No heavy band (Erowid has none). IV and smoked stay DoseWiki's; the IV
"peak 3–5 h" looks wrong but has no source to replace it yet. Erowid has no
heroin effects page; its dose page (already used) carries the timings.

**Erowid's terms.** Its pages say "Permission required before publicly
reproducing Erowid info", and this repo is public. The saved page copies were
taken out of the tree (still in commit 7f1d382 on this branch; delete the branch
after merging to drop them from GitHub); `data/sources/erowid/manifest.json`
keeps URLs, dates and sha256 fingerprints.

- [ ] **Ask Erowid for permission** to use its dose tables, credited, in this
  non-commercial harm-reduction app (owner to send, via Erowid's contact page).
  One request covers every substance using Erowid figures: DMT, 5-MeO-DMT,
  ketamine, heroin, oxycodone, psilocybin, mushrooms, DXM. If Erowid says no,
  replace those figures with sources needing no permission (labels, studies)
  where they exist. Draft:

  > Subject: Permission to use Erowid dose tables in a non-commercial harm-reduction app
  >
  > Hello Erowid team,
  >
  > I'm a psychedelic therapy researcher and clinician, and I maintain Field Notes, a free, non-commercial, offline journal and safety companion for people who use psychedelics and other substances (github.com/sparkly-quasar/field-notes). It shows dose ranges and durations when someone logs a dose, and flags risky combinations. Nothing leaves the user's device.
  >
  > Our reference was built on an open-licensed dataset that turned out to have serious errors, such as oral DMT listed as active and a 1–4 hour IV heroin peak. We've been correcting it against Erowid's dosage tables, because they're the most trusted source we know. So far that covers DMT, 5-MeO-DMT, ketamine, heroin, oxycodone, psilocybin, mushrooms and DXM.
  >
  > Could we have permission to include those figures, the numbers only and not your page text, with a credit to Erowid on every entry that uses them and a link to the source page? We're glad to word the credit however you prefer, and to send you the errors we found in case they're useful.
  >
  > Thank you for decades of honest information.
  >
  > [Your name]

**Step 3, to do (coverage gaps).**
- **Ibogaine had no interactions at all.** Added to `interactions.rs`: ibogaine
  + QT-prolonging drug (methadone, cocaine, alcohol, as the source names them)
  and ibogaine + CYP2D6 inhibitor (methadone so far), both danger, with new
  `qt_prolonging` / `cyp2d6_inhibitor` classes people can give their own meds.
  Sources: Koenig & Hilber 2015 (PMC4382526), Knuijver 2024 (PMC11102648).
  Still to source before adding: opioids generally, alcohol/benzo withdrawal
  seizures, serotonergic drugs, and the named strong CYP2D6 inhibitors
  (paroxetine, fluoxetine, bupropion; Glue 2015 not yet read). Its doses are
  mg/kg, which the form can't take, so they're never classified.
- **No dose data:** 30 entries (incl. Salvia, Lithium, Khat, Tobacco), plus empty
  routes for Ayahuasca (defensible), Datura, Scopolamine and others.
- **Missing:** Peyote, San Pedro, Salvia divinorum by that name, esketamine.
- **24 street names map to more than one substance** ("speed", "dexedrine",
  "smiles", "death"). They fail safe (the name index refuses ambiguity) but
  don't resolve.
- **230 entries have no psychoactive class.** Low impact: combo checks get
  classes from `interactions.rs`, not DoseWiki.
- DoseWiki's own interaction lists agree with each other (no pair is dangerous
  one way and caution the other).

### Phone settings for the owner — v0.22.1 (owner's request, 2026-10-03)

The gear next to Help used to appear only for other people on the server; the
owner's phone now has one too, with:

- **Pairing and un-pairing the owner's own devices from the phone.** Before,
  this was desk-only, on the reasoning that a phone is the device you lose. Now
  it's allowed **with a second factor** (`owner_auth.rs`): the journal's password
  when it's encrypted (checked by opening the file afresh, never stored), or else
  a **phone PIN** set in Settings on the computer (salted, stretched SHA-256 in
  `phone_pin.json`); with neither, it stays off. 5 wrong tries lock it for 15
  minutes, counted on the computer. Listing devices needs nothing. Owner's
  decision: password if encrypted, else PIN. `my_devices`, `pair_own_device`,
  `unpair_my_device` moved out of `OTHERS_ONLY`; `owner_device_auth` is new and
  owner-only; `set_phone_pin` is desktop-only.
- **This phone** (for everyone): discreet mode, what's kept for offline use with
  **Clear what this phone keeps** (queued entries are never cleared), and the
  Home Screen pairing link. The owner also gets **Updates** (status, and the
  existing install flow).

### Share an entry as a PDF — v0.22.2 (owner's request, 2026-10-03)

`src/lib/pdf.ts` writes the PDF itself (no dependency): Helvetica and
Helvetica-Bold, the PDF standard fonts, so nothing is embedded; WinAnsi text,
other scripts as "?", emoji dropped; US Letter; title, times, rating, set and
setting, a timeline of doses and moments with clock time and T+ from the first
dose (a line per day for trips past midnight), and the write-up. The title,
times and doses are always in; the rest is chosen per export. Built in the
frontend so it works the same on the desktop (`save_pdf_file`, desktop-only),
a connected laptop, and a phone, online or not (Share sheet via
`navigator.share` with a file where the phone has it, else a download).
Real names even in discreet mode, said on the screen.

### Write-ups asked for by kind — v0.22.1 (owner's decision, 2026-10-03)

`ExperienceSummary.writeup_expected` (computed in `db::list_experiences`, never
stored): an ended entry asks for a write-up when any substance in it falls in
`stats::ASKS_FOR_WRITEUP` (psychedelics, entactogens, dissociatives, "other",
i.e. anything unplaced), or it has no doses. Stimulants, sedatives, alcohol, opioids
and cannabinoids alone don't. `writeup_skipped` still wins; entries waiting on a
phone, and older servers, count as asking.

### Street names resolve to the substance — v0.22.1 (owner's request, 2026-10-03)

`field_notes_core::names::NameIndex`: a typed name means a substance only on a
whole-name match, the person's own catalogue first, then the reference's names,
then its street names of 3+ characters that mean exactly one substance ("L",
"E", "X", "K" stay as written). Used by `canonical_name` (exposed; answered
locally by a disconnected laptop; a phone offline keeps the wording) for the
dose forms (`NameHint.svelte`: "“acid” is LSD, so it's saved as LSD · Keep
“acid”") and by `stats::usage_stats`, which groups existing doses by meaning
without changing anything stored. The paste importer keeps its own, looser
rule (prefixes too), since its preview is reviewed before saving.

### Shipped in v0.21.7 — the 2026-10-02 to-do list

All six items below shipped, with these notes:

- **1. Tab indicator:** a tinted pill behind the active tab (`nav button.on`),
  with a 2px outline under forced colours.
- **2. 5-MeO-DMT:** `ROUTE_OVERRIDES` in `pw.rs` (`RouteSpec`), with
  `PwRoa.heavy_max` for a bounded heavy band and `PwInfo.dose_note` for the
  source credit. Threshold is the low end of Erowid's figure (1 mg smoked,
  3 mg insufflated). The upstream draft via `contribute.rs` was **not** done.
- **3. Drinks:** `drink` unit (US standard drink, 14 g) with quick picks. DoseWiki's
  Alcohol ranges mix UK units and US drinks inconsistently (strong 6+ drinks sits
  above heavy 5–6 units), so a logged drink is **not** classified against them
  (`sameUnit` keeps them apart). Normalising needs a trustworthy reference
  first.
- **4. Hits:** `hit` unit, default for smoked/vaporized cannabis
  (`defaultUnitFor(substance, route)`). THC % is not recorded yet.
- **5. Trends:** `src/lib/Trends.svelte`, under the tiles in `UsageStats`.
  Amount is the **total per experience** (per-dose medians made redosed
  experiences look smaller), shown without reference bands since those are
  per-dose. Only rising psychedelic amounts (not entactogens) get the "working up
  gradually" title and note. Not built: ratings against spacing.
- **6. `server_update_status`:** it never waits on the network (the check runs on
  its own thread). It now copies its state out of the lock before reading the
  database, and a check that panics (e.g. no updater plugin, as in the bare test
  portal) is recorded as a failed check rather than leaving `checking` on. The
  original hang was only seen through the screenshot proxy and wasn't reproduced
  on a real paired phone.
- **Also:** MDMA/MDA/MDEA/methylone get an `entactogen` class; entactogen +
  psychedelic is a "note" with its own advice, ahead of the stimulant +
  psychedelic rule.

### The 2026-10-02 to-do list, as written

1. **Phone: show which tab you're on.** The bottom bar marks the current tab only
   by tinting its label and icon (`class:on`, `aria-current`), which is easy to
   miss. Give it a clear indicator (a filled pill or bar behind the active tab),
   still readable in Dim (red) and discreet mode.
2. **5-MeO-DMT dose ranges are wrong in the lookup.** The bundled DoseWiki entry
   lists an **Oral** route (it is not orally active), with "heavy" a flat 30 mg
   above "strong" 8–15 mg, and "Inhaled" duplicates "Smoked". Replace its routes
   with the owner's spec below, in a small override table in `pw.rs` (like
   `EXTRA_ALIASES`) so it survives a DoseWiki refresh, credit Erowid for the
   smoked and insufflated figures where the ranges are shown, and draft the fix
   upstream via `contribute.rs`.
   - **Oral: remove.** Not orally active.
   - **Inhaled: remove** (duplicate of smoked).
   - **Smoked/vaporized** (Erowid): threshold 1–2 mg, light 2–5, common 5–10,
     strong 10–20. Onset 0–30 s, peak 1–15 min, duration 30 min, after-effects 1 h.
   - **Insufflated** (Erowid): threshold 3–5 mg, light 5–10, common 8–15, strong
     10–25. Onset 5 min, peak 10–30 min, duration 30–45 min, after-effects 1–3 h.
   - **Intramuscular** (owner): low 0.5–1 mg, medium 1.5–3, medium-high 5–7,
     high 8–12. The app's tiers are threshold/light/common/strong/heavy, so map
     low → light, medium → common, medium-high → strong, high → heavy (8–12), and
     leave the gaps between bands as gaps. The route must be named `IM` to match
     the dose form's route list.
   - **Sublingual: remove.** Erowid has only a single "light 10 mg" figure; the
     owner chose to leave the route out rather than show a near-empty one.
3. **Alcohol in drinks.** The dose form's units (mg, µg, g, ml, tab, capsule, pill)
   can't say "1 beer". Add a **drink** unit (one standard drink) with quick picks
   for beer, wine, a shot and a mixed drink (a mixed drink counts its shots, since
   it varies most). DoseWiki's Alcohol ranges mix "units" (UK, 8 g ethanol) and
   "drinks" (US, 14 g): normalise to one before comparing a logged amount against
   the ranges, and say which one the app means.
4. **Smoked or vaped cannabis in hits.** DoseWiki's smoked ranges are mg of THC,
   which nobody can count. Add a **hit** unit for smoked and vaped routes. A hit
   isn't a fixed dose (strength, device and inhalation all vary widely), so hits
   are never compared against mg ranges; optionally record the product's THC %.
   Edibles stay in mg THC.
5. **Stats: trends.** A section that spots and reports patterns over time, in the
   same neutral voice as the rest of Stats ("nothing here is a judgement"). A trend
   appears only once each period has **at least 3 experiences** of what it's
   about. Each trend comes with a **visual**: a small chart of the thing it
   describes, not a sentence alone. Owner-approved preview (2026-10-02):
   - **How often** is the headline: experiences per month as bars, the earlier
     period hollow and the recent one filled, each period's average dashed.
   - **Time between:** experiences of one substance on a timeline with the gap
     in days above each, and the tolerance note underneath.
   - **Dose over time:** a dose line against the reference bands. For
     psychedelics it carries the note that starting low and working up gradually
     is a common way to work with them. No "flagged" or "not flagged" language
     anywhere.
   - **Redosing:** one square per experience, filled when there was a redose,
     with the number of doses inside.
   - Wording describes rather than evaluates ("More experiences lately",
     "closer together"); direction chips (↑ / ↓) in neutral grey, never warning
     colours. Tap any chart for details, as elsewhere in Stats.
6. **Check whether `server_update_status` can hang the portal** (unverified).
   While taking screenshots against a test portal with no internet, a second call
   from the phone blocked, and every later request queued behind it until restart;
   the first call failed within ~300 ms. Find out whether a real paired phone can
   hit this (a lock held across a network call is the first suspect).

### Earlier

v0.14.1 (2026-10-01) was v0.14.0 plus code cleanup, no behaviour change. v0.14.0 brought usage stats, import timestamps in the
backend, the whole-word combo-matching fix, split date/time fields, a manual update
check, and phone-installed server updates. Next, then:

1. **Real-device checks the release couldn't do:** tap a dose time on iPhone and in
   the Mac app (no calendar should open); install the *next* release from a phone.
2. **Owner decisions still open:** stats export, and Companion access to stats.
3. **#1 Phase 3b — on hold.** See the note at the end of this section.

The plain-entries write-up below is kept for the decisions it records (above all the
2026-07-14 crisis-scan decision), not because it's pending.

### Plain journal entries (not a drug session) — ✅ shipped in v0.5.0

Today an entry **has to be a session**. If you just want to write about your day, the
app has nowhere to put it, which quietly narrows a journal into a drug log. It should
be possible to write a plain text entry, in the same journal, alongside the sessions.

- **Model it explicitly, don't infer it.** The tempting shortcut — "an experience with
  zero doses is a note" — is wrong: a session where you haven't logged the first dose
  *yet* looks exactly like a note, and it would flip type under you mid-session. Add a
  `kind` column (`'session' | 'note'`, defaulting to `'session'` so every existing row
  keeps its meaning) and branch on it.
- **The crisis scan does NOT run on journal prose — owner's decision (2026-07-14).**
  The journal is private; the app must not read over the user's shoulder. `crisis.rs`
  fires in exactly two places: (1) what the user *says to* the Companion in an active
  chat (self-harm / harm-to-others intent), and (2) the deterministic combo checker
  when a dangerous interaction is flagged. Journal entries — session notes, timeline
  notes, and plain entries — are saved as written and never scanned. (The phone's
  timeline-note scan was removed for the same reason.) Don't relitigate this by
  "adding safety"; the guardrails live where the user is talking to something, not
  where they're talking to themselves.
- **The UI should get quieter, not just different.** A plain entry has no doses, no
  timeline, no combo warnings, no elapsed-time header. It's a title, a body, a date.
  Resist re-using the session layout with the drug parts hidden.
- **It's the phone's missing verb.** `/m` currently can't take a note at all without a
  live session — the Now tab starts from "log a dose". A plain entry is the obvious way
  to jot something at 3am without pretending it's a session.
- **Downstream, mostly free:** Obsidian export writes them as ordinary Markdown notes;
  the Companion can read them for context; the substance log ignores them by definition.

**Phase 3b shipped (2026-10-03, owner's request), as recorded under Phase 3b above.**
The rest of this paragraph is the reasoning it was held on.

**Phase 3b stays on hold until 3a has been used enough to know.** Since v0.12 a
*laptop* client queues offline under SQLCipher with the safety checks intact, so the
only gap left is the **phone** while the server is asleep. Offline capture is a *separate
project*, not a follow-up commit: it's gated on the WASM port of `interactions.rs` and
`crisis.rs` (so the safety checks don't go dark offline — that's a blocker, not polish)
and on a real decision about phone-side encryption. The "known constraint" above —
the desktop must be awake to serve — is the thing 3b exists to fix. **Find out how
often that actually bites** before committing to it.

---

## Related project — Cairn

`sparkly-quasar/cairn` (public) — the guided local-LLM installer Field Notes
builds on. Shipped through Phase 3 (Simple setup + Explore catalog + Remote
access) with signed installers + auto-update. **Remaining:** Phase 4 — advanced
mode (quantization / context length / logs) and a bundled Python sidecar to drop
the Docker dependency. (App self-update already shipped.)
