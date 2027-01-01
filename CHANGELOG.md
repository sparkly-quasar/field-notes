<!-- SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0 -->
# Changelog

User-facing notes, one section per released version. The release workflow reads
the section whose heading matches the tag (`## vX.Y.Z`) and uses it as the
release body — which is also what lands in `latest.json` and what the in-app
"a new version is available" prompt shows. So: write for the person who will
read it inside the app, keep it to what changed, and don't put download links
or Gatekeeper/SmartScreen help here (those are added to the GitHub release page
after publishing — see RELEASING.md).

The heading must be exactly `## vX.Y.Z`, matching the tag. Newest on top.

## v0.48.0

- **A dose shows on the chart as soon as you log it.** It starts as a dotted
  line, and turns solid once its effects may have begun.
- **Soon to be active.** A new list under the chart has what you've logged but
  likely don't feel yet, and when effects usually begin. From the earliest time
  they could begin, a dose moves to **Likely still active**.
- **Redoses are easier to see coming.** The first dose keeps its solid line, the
  two together are dotted above it, and the list says which range they reach
  combined.
- **The combination check includes doses still coming up,** when you fill it in
  from what's active.

## v0.47.1

- **End trip report is at the bottom of every live trip report.** On the phone
  it's a full-size button on the report's own page and on its card on Today. On
  the computer it's at the bottom of the live screen, and asks once before
  ending.
- **A way out of the red screen.** While the dim (red) screen is on, every page
  on the phone has **Turn off red** at the top. Before, the switch went away with the
  live trip report, so ending one could leave you in red.

## v0.47.0

- **Forgot your password? There's a way back now.** If your journal is on
  someone else's computer, you can have a **recovery code**. On the locked
  screen, choose **Forgot your password?**, type the code, and pick a new
  password. Your entries stay as they were.
- **Get your code while you still know your password.** New journals show one
  when they're set up. If you already have a journal, open it and choose **Get
  a code**, on Today or in your settings. It's shown once, so save it in a
  password manager or on paper. The server can't look it up, and the person who
  runs it can't use what's stored there to open your journal.
- **No code? Start over without losing the old journal.** The person who runs
  the server can choose **Forgot password** beside your name in People &
  devices. You keep your devices, choose a new password and begin an empty
  journal. The locked one is set aside, not deleted, in case you remember its
  password.
- **The locked screen says whose journal it is,** so you can tell if you
  opened someone else's link by mistake, and explains why journals lock.
- **Updating locks everyone's journal,** as always. If you run a server, check
  that people know their passwords before you install this.

## v0.46.0

- **The last four weeks, at a glance.** Stats now opens with a plain summary:
  how many days you logged something, how many days each drug class came up and
  which clearly changed, and days with a psychedelic, entactogen or
  dissociative beside days with only other things. If it's happened on three
  days or more, it also shows days with a stimulant by day and a sedative,
  drink or opioid by night (coffee doesn't count).
- **Combinations across separate entries.** The summary lists doses the
  interaction checker warns about that were active together, even when you
  logged them as separate entries. It knows only some combinations, so one
  missing from the list isn't an all-clear.
- **Only numbers are read.** It's worked out from doses, times and drug classes,
  never from anything you write. Discreet mode hides the combinations.

## v0.45.1

- **Your plan comes with you.** Start a trip report from a plan and the live
  report now shows **Your plan**: every dose, which ones you've logged, and an
  **I'm taking this now** button on the rest. It fills in the dose for you to
  check and log. Your notes and the limits you set are there too.
- **Already started a trip report?** Open the plan and choose **Use it with the
  live trip report**.
- **Doses go where you want them.** While you have a live trip report, logging
  a dose shows **Goes in**: the live trip report or its own entry. It starts on
  the live report, so a dose logged from the journal on the computer no longer
  ends up on its own.
- **Find a plan that's under way.** Plans whose trip report is live are at the
  top of Plan, under **Happening now**, with a button back to the report.

## v0.45.0

- **Adding people and devices is simpler.** Settings has a new **People &
  devices** section: everyone who keeps a journal on your computer, with their
  own devices under their name. **Add a person** goes one step at a time (name,
  invite, connect their phone), and **Add a device** is beside each person,
  including you. If you stop partway, **Finish setup** picks up where you were.
- **Unused codes don't linger.** Leave a pairing code before anyone scans it and
  it stops working. If you copied its link, it keeps working and shows as
  waiting to connect until you un-pair it.
- **Know what you're agreeing to.** Someone joining your server now sees, on
  their own phone and before they choose a password, that their journal is kept
  on your computer, what you can and can't see, and that removing them deletes
  it.
- **This computer** is a new section for the connection, Server Mode and using
  another computer as your server. "This server hosts a community" is now
  **Community mode**, under People & devices, and works the same way.

## v0.44.1

- **Pairing codes keep up with Tailscale.** If you showed a pairing code before
  Tailscale had connected, it pointed at 127.0.0.1, which only works on this
  computer, and it stayed that way after Tailscale connected. Codes now redraw
  as soon as the address changes.
- **No dead codes for other people.** When you add someone to your server, their
  code and link appear only once this computer is connected to Tailscale. Until
  then you'll see what to finish first.

## v0.44.0

- **Arcs in your PDFs.** Saving or sharing a trip report as a PDF can now
  include the arcs chart, the same one you see on screen: each substance's
  likely effect over time, with your moments on it if you include moments. A
  plan's PDF can include how its doses would likely overlap. Both are ticked
  by default and can be left out. A trip report's chart shows only its own
  doses, never anything else you had going.

## v0.43.0

- **Share a trip report with someone on your server.** From a finished trip
  report, **Share with someone here…** sends it to one person who has allowed
  it in their Journal, under Shared. Choose what goes: intention and setting,
  moments, the write-up, the rating, and doses, which stay out unless you tick
  them. **Preview** shows exactly what they'll see. They accept or decline, and
  you only learn which.
- **Reports shared with you stay apart from your own.** They're in Journal →
  Shared, never in your Stats, Today or combination checks, and you can delete
  one any time.
- **Have a shared report disappear.** The sender can choose 1 day, 1 week or
  30 days after it's accepted, and the person receiving it is told before they
  accept. It can't stop anyone copying, screenshotting or photographing it, and
  the app says so. Disappearing reports are left out of backups.
- **Send a sit to the person you sat for.** On a trip report kept while
  sitting, **Send to the person you sat for** gives them the record, with
  doses included. They can leave anything out and rename it, and once they
  accept, it's a trip report in their own journal, with your notes marked as
  yours. Your rating isn't sent.
- **Most recent gap in Stats.** Each Spacing card now shows the most recent gap
  beside the median and the shortest, so you can see if your spacing is
  changing.
- **Resume a trip report ended by mistake** on the phone. For six hours after
  ending one there, **Resume** brings it back. Clearing the end time in Edit
  details does the same. **End…** has moved under ⋯ on a live trip report.
- **"Now" means when you save.** On the phone, a moment or dose time left at
  "now" is saved as the time you tap Save, not when you opened the form.
- **Save a plan as a PDF,** from beside Save plan, on the computer and the
  phone.
- **Getting ready** adds "Wait to eat until two hours after the peak" for plans
  with a psychedelic, and "Water and something to eat nearby" is now "Water
  nearby, and food for later".

## v0.42.1

- **The Linux AppImage starts for everyone.** A file inside it could only be
  run by its owner, so some ways of opening it, like the AppImage catalog's
  test, stopped with "Permission denied". Nothing else changed.

## v0.42.0

- **The Companion and AI import are gone.** Field Notes no longer has a chat
  or uses a local AI model, so the Talk tab, AI "Import" and the Companion
  settings are no longer there, on the computer or the phone. **Get help now**,
  the interaction checker, the dose reference and **Paste a log** all work as
  before. Your journal isn't touched.
- **If you set up the Companion before,** Ollama and its model are still on
  your computer, taking several gigabytes. Field Notes doesn't need them any
  more. To free the space, uninstall Ollama the way you would any app, then
  delete the `.ollama` folder in your home folder, which holds the models.
- **Lock your journal from your phone.** If your journal is on someone else's
  computer, Settings under your name now has **Lock my journal now**, and it
  locks by itself once nothing has read or written it for a while. That's 8
  hours unless you choose 1 hour, 24 hours or "only on a restart". This applies
  to journals that were already set up, so after a long break you'll be asked
  for your password again.
- **Community servers.** If your server is for a group or an organisation,
  turn on **This server hosts a community** in Settings → Devices & sync →
  People. It never keeps anyone's password (any it was keeping are forgotten
  straight away), and every journal locks when it isn't used.
- **What the person running a server can and can't see** is now written down,
  plainly, including what isn't protected yet. It's linked from People in
  Settings.
- **The live trip report is one column,** with the timeline and logging
  across the full width.
- **Tag who'll be there in a plan.** Under **Who'll be there**, you can tag
  someone who shares your server, from the same people you can tag in a dose.
  When you save, they're sent the whole plan (intention, setting, every
  planned dose with its amount and timing, limits and what's ticked on the
  prep list) so they know what they'd be agreeing to. They can add it to
  their own plans or decline, and you see which. Who else is tagged and how
  it went stay with you. Save again and a tag still waiting gets the new
  version; untag them or discard the plan and it's taken back.
- **Start a trip report from a plan.** **Start trip report** at the bottom of
  a plan starts a live trip report with the plan's name, intention and
  setting, sets the plan beside it, and fills the first planned dose into the
  dose form. It's filled in, not logged: you log it when you take it.
- **Getting ready** adds "Eat a light meal 2-3 hours before dosing".
- **Settings on the phone shows your server's version,** for everyone who
  uses the server, even with a locked journal.

## v0.41.0

- **Search your journal on the computer.** A search box above the journal
  finds entries by title, write-up or substance as you type, the way the
  phone's Journal already could. Part of a word is enough ("ket" finds
  ketamine), accents don't matter, and with several words an entry has to
  match all of them. Open an entry and go back, and your results are still
  there.
- **Read a dose's exact time off the chart.** On a chart of what's likely
  active, point at or tap a dose's mark to see when it was, what it was and
  how much. Tap it again to hide it.
- **Setting up the Companion on a Mac no longer needs Homebrew.** Without it,
  Field Notes downloads Ollama's own app from ollama.com, checks that Ollama
  signed it, and puts it in your Applications folder.
- **A clearer first launch on a Mac.** macOS could call a downloaded copy
  "damaged". It should now say the app was blocked, with **Open Anyway** under
  Privacy & Security in System Settings.

## v0.40.0

- **Plan an experience before it happens.** A new **Plan** section (on the
  phone, a tab in Check) for laying out what you'll take, how much and when,
  with your intention, setting and who'll be there. Each substance shows its
  dose ranges, timings and the interactions the reference lists as soon as you
  name it. The amount is left for you to choose; once you type one, the plan
  says where it falls ("a strong dose by the reference"). The plan's doses are
  checked together at their planned times, along with anything you logged in
  the two days before, and drawn on a chart of how they'd likely overlap. When
  nothing is flagged, it says plainly that this isn't the same as safe.
- **Limits and a prep list.** Write down limits you're setting for yourself,
  and tick through an optional **Getting ready** list: tested what you have,
  checked your regular medications, someone knows where you'll be, who to call
  if it gets hard, water, a way home, time to rest. Add your own items too.
  It's a reminder; nothing waits on it.
- **How it went.** Once a plan's time has passed, pick the trip report it was
  for, or say it didn't happen. The plan is then shown beside what you logged,
  substance by substance, with your intention and limits as you wrote them:
  something to notice, not a score. The trip report shows it too.
- **Plans stay apart from your journal.** Nothing planned ever counts as taken,
  in Today, Stats or the combination checks. Discarding a plan removes it from
  the journal file entirely (a backup made earlier still has it). Plans live on
  your computer, so a phone needs to reach it to open them.
- **Mushroom and truffle strains.** A mushroom or truffle dose can say which
  strain it was, with the strains you've logged before suggested first. Stats
  shows each strain's experiences, usual amount and average rating, and counts
  a strain's other names as one (NSS and Natalensis, PE and Penis Envy).
- **How strong a strain has been measured.** The psilocybin mushroom reference
  now charts how much psilocybin labs have measured in dried mushrooms, by
  species and cultivar, with its sources. A dose of a measured strain says about
  how much psilocybin and psilocin its dried grams would hold. "Natalensis"
  notes that most of it is probably P. ochraceocentrata.
- **A lower microdose line.** A microdose of psilocybin is now up to 2 mg (was
  3 mg), and of dried mushrooms up to 0.2 g (was 0.3 g; 2 g fresh). Strains
  measured stronger than usual get a lower line of their own, and 4-AcO-DMT
  follows psilocybin to 2 mg. Stats reads past doses by the new line.
- **Grinding, mixing and storage.** The mushroom reference explains how
  grinding and mixing even out a dose, and how storage changes it (powder can
  lose about half its psilocybin within a month). A mushroom dose form notes
  this for powdered and very small doses.

## v0.39.2

- **The phone's bottom bar stays at the bottom.** On an iPhone, scrolling
  the journal could leave the bar with Today, Journal, New and the rest
  drawn halfway up the screen, with a faint blurred copy of it underneath.
  The bar, and the bar of buttons on an open entry, now have a plain solid
  background in place of the see-through blur, and stay put. This change
  reaches your phone once the computer it connects to is updated.

## v0.39.1

- **Updates come back on their own on a Mac.** After installing an update,
  from a phone or on the computer, Field Notes could close and not open again.
  The phone said "Restarting…" and then couldn't reach the server until
  someone opened the app at the desk. macOS was still checking the new
  version when the old one closed, and the new one closed with it. Now the
  app waits until the old version has fully closed, then opens again the way
  it does when you open it from Finder. This applies from the next update on:
  installing this one may still need Field Notes opened by hand once.

## v0.39.0

- **Sleep, substance by substance.** If you answer the morning "How did you
  sleep?", Stats now compares, for each substance, how you rated the nights
  you took it against the nights you didn't. Each gets a bar running left for
  worse sleep and right for better, with its averages and night counts
  printed beneath. A dose counts for a night if it was taken in the 24 hours
  before bed, and coffee, sleep aids and regular medications are included. A
  substance appears once it has three nights each way. It's for noticing, not
  concluding: a sleep aid is taken on nights already expected to go badly, so
  it can look worse than it is. Pick one substance to see its own comparison.
  Turning the morning question on or off is now a clear button rather than a
  link in the note.
- **Sitting for someone, with your attention on them.** The first time you
  start a live sit on a device, a short note covers the basics: tell them
  you're keeping a record and that it's theirs, leave out who they are, stay
  off the phone, and turn on Do Not Disturb (Field Notes can't do that for
  you). It's under Sitting tips after that. **Mark moment** saves the time in
  one tap so you can add the words later; until you do, it reads "Marked ·
  add words". On the phone, the live card now leads with + Their dose and
  Mark moment. Starting a sit also reminds you to keep their name and
  initials out of the title and notes.
- **Sharing your computer the safer way.** When you pair someone's first
  device in Settings → Devices & sync → People, Field Notes now walks you
  through it: they use their own Tailscale account, and you share just this
  computer with them from Tailscale's Machines page, instead of signing them
  in to yours, which would open every device on your tailnet to them.
- **The Borax combo, recognized by name.** Type "Borax combo" (or Blue Bliss,
  or Pink Star) into the combination checker and Field Notes now knows it means
  a stack, not one thing: a benzofuran releaser, a stimulant and a short
  tryptamine. It checks the real substances behind the name, and says plainly
  where the name comes from, a 2014 grey-market recipe rather than a validated
  protocol, and that the "gentler than MDMA" reputation isn't supported by the
  evidence. A slider walks the recipe's own figures up and down its intensity
  scale and plots each part against its dose-reference range, so an amount
  drifting into a strong dose is something you can see rather than a number you
  can't place. The parts stay checked for interactions, with a note that the
  stack layers poorly with anything added at the peak. Methamphetamine is not
  offered as a substitute.

## v0.38.0

- **Never Use Alone on the help screen.** "Get help now" now lists Never
  Use Alone, a free, confidential US line, open 24/7, at 800-484-3731 or
  877-696-1996. If you're using on your own, someone stays on the phone
  with you and sends help to where you are if you stop responding.
- **A warning as a day's acetaminophen or ibuprofen adds up.** Logging
  acetaminophen (paracetamol) or ibuprofen now adds up every dose of it in
  the 24 hours around it, across all your entries, and warns as the total
  nears or passes the daily maximum: for acetaminophen a caution from 3 g
  and a danger past 4 g; for ibuprofen a note from 900 mg, a caution past
  1,200 mg and a danger past 3,200 mg. Tablets with a strength count by
  weight; doses with no amount are named as not counted.
- **Names look up the right substance.** A name that isn't a reference
  title could match an unrelated entry that merely mentioned it, so
  "Acetaminophen" could open Armodafinil. Names now only match a
  substance's own names, on the desktop and on the phone.

## v0.37.1

- **Acetaminophen and ibuprofen by the names you know.** Logging
  acetaminophen, APAP, Tylenol or Panadol now finds paracetamol in the
  reference, and Advil, Motrin or Nurofen finds ibuprofen, so their dose
  ranges and interaction warnings show up.

## v0.37.0

- **Microdoses apart from full doses in Stats.** When you microdose, Stats
  now counts full-dose experiences and microdoses separately, and measures
  spacing between full doses only, so a microdose every third day doesn't
  read as a full dose every third day. Your microdoses' own rhythm is shown
  beside it, and a new card counts them over the last 30 days, 90 days and
  year together, whatever range you've picked.
- **San Pedro and peyote without an estimate.** Dried cactus with no
  estimate of its mescaline is now read at a typical strength, 1% for San
  Pedro and 3% for peyote, and the dose form shows how far off that could
  be: San Pedro has measured anywhere from 0.05% to 4.7%. Your own estimate
  still replaces it. Fresh cactus is mostly water, so it isn't guessed at.
- **Truffles are truffles.** Psilocybin truffles were being read as dried
  mushrooms, so a usual 15 g of fresh truffles showed as a heavy dose. They
  have their own entry now and are read as mg of psilocybin, at a typical
  0.1% fresh or 0.5% dried.
- **Mescaline microdoses up to 50 mg.** The microdose cutoff for mescaline,
  and for a cactus's estimate, is now 50 mg (it was 30).
- **Microdoses noticed in more places.** The dose form now says "microdose"
  even for a name the dose reference doesn't know, such as a mushroom strain,
  as Stats already did.
- **How strong plants tend to be.** The dose reference now says how much
  the active compound varies in mushrooms, kratom and salvia.

## v0.36.2

- **Check again checks again.** On the phone, Settings → Updates → Check again
  used to show what the computer had found the last time it looked, up to 15
  minutes earlier, so a version published moments ago didn't show up. Now it
  asks for the newest version right away, and the button waits while it looks.

## v0.36.1

- **Talk when Stats has the bottom bar's last spot.** On the phone, choosing
  Stats for the last button in the bottom bar used to leave no way to reach
  the Companion. Now a speech bubble at the top of the screen, next to
  Settings, opens Talk. It only shows while the Companion is on, and Settings
  tells you where Talk went.

## v0.36.0

- **Sedatives, and alcohol on its own.** The drug class that was called
  "Depressants" in Stats is now "Sedatives": sleeping pills, benzodiazepines,
  GHB, gabapentin and the like. Alcohol has a class of its own, so a steady
  drinking pattern can't hide a change in how often you take a sleeping pill
  or a benzo, or the other way round. Combination warnings still call these
  depressants, since slowed breathing is the reason they're risky together.
- **Your routine medications' own trends.** Routine doses still stay out of
  Trends overall. Pick one on its own in Stats and Trends now tells you when
  its amount per day has clearly changed, and for a stimulant, when your last
  dose of the day has moved two hours or more. If you've set a bedtime, it
  also says how many of those days ended close to it. A steady prescription
  stays quiet.
- **As-needed nights in the drug-class card.** A night with only an as-needed
  medication in it, like a sleeping pill on a bad night, no longer counts as a
  sedative experience in Trends' drug-class card. Taken alongside something
  else, it still counts.

## v0.35.5

- **Doses in ml get their dose range on the chart.** A dose logged in the
  reference's own unit when that unit isn't a weight, like 1,4-butanediol in
  ml, was drawn as a dashed timing-only line marked "no tier", even though the
  dose form and Stats already placed it. It now sits at its height on the
  chart, with the light, common and strong lines behind it.
- **One time instead of a range of one.** When the reference gives a single
  figure, such as an onset of 10 minutes, the row read "Effects usually begin
  7:07 PM–7:07 PM". It now says "around 7:07 PM".

## v0.35.4

- **Update from your phone during your own live trip report.** Installing an
  update on the computer from a paired phone used to be refused while your
  trip report was open. Now the phone says what happens and lets you go ahead:
  the report stays open through the restart, and doses and moments you log
  while the computer restarts are kept on the phone and sent once it's back.
  Someone else's live trip report on the same server still holds it back, so
  nobody is cut off mid-sit without a say. This takes effect once the computer
  is on v0.35.4, so update it from the computer this once.
- **Updating the laptop mid-sit.** Pressing Install with a live trip report
  going now says what the restart does first, with Restart now or Not now.
  When Field Notes comes back, it opens that report's live view again by
  itself.

## v0.35.3

- **The chart comes first.** Every trip report now opens with its chart at the
  top: live or finished, yours or one you're sitting for, on the phone and the
  laptop. On the phone it sits above the timeline; on the laptop, above the
  intention, setting and write-up. Your own live report shows its chart when you
  open it, too, not only on Today.
- **Moments sit on their line.** A moment's dot on the chart could land beside
  its line, most often during a come-up or as the peak starts to fall. Each dot
  now sits on the line it belongs to.
- **A fast come-up starts at the bottom.** For something that kicks in within
  minutes, like vaped cannabis, the line started partway up the chart. It now
  rises from the bottom at the time of the dose, and never before it.
- **"You're sitting" while it's live.** A trip report you're sitting for said
  "You sat for someone" even while the sit was still going. It now says "You're
  sitting for someone" until it ends.

## v0.35.2

- **Everyone on a server can choose their own name.** Until now only the
  server's owner could change how their name appears to everyone else; anyone
  else kept the name the owner gave them when adding them. Now each person sets
  it themselves, under **Tagging** in the phone's settings, or in Settings on a
  laptop connected to the server. You can only rename yourself, and no two
  people on a server can go by the same name.

## v0.35.1

- **While you're sitting, the phone's Now screen is about you.** The chart of
  what's still active now shows your own doses, under its own heading, and the
  report you're sitting for keeps its chart inside it (**Open trip report**).
  Check lists only what's active in you, too.
- **San Pedro and peyote can show a dose height.** When you log cactus, you can
  add about how much mescaline it held, in mg, or the batch's strength as a
  percentage and let the app work out the mg. That estimate is read against
  mescaline's ranges, so the chart shows light, common or strong, and says
  "about 250 mg mescaline" beside the weight. Leave it blank and the chart shows
  the timing only, as before: the weight of cactus is never compared.

## v0.35.0

- **Sitting for someone.** Start a live trip report as their sitter, or tick
  "I was sitting for someone" in Edit on one you've already started. Its doses
  are theirs: its active doses and combination warnings show only what they
  took, and none of it counts as yours on Today, in Check, in your combination
  checks or in Stats. Anything you take while sitting goes in its own entry
  (on the phone, **+ Log my own dose** on the live card). The Companion knows
  the doses aren't yours, and won't log a dose into a report you're sitting for.
- **San Pedro and peyote are cactus, not pure mescaline.** San Pedro powder,
  huachuma, Peruvian torch and peyote now have their own entries, logged in
  grams, with mescaline's timings and interaction warnings. They have no dose
  ranges, because how much mescaline a cactus holds varies too much for a
  weight to say how strong a dose is, so a few grams of San Pedro is no longer
  shown as a heavy dose of mescaline. A dose you already saved as Mescaline
  stays as it is: open it and change the name to San Pedro to move it.

## v0.34.6

- **San Pedro is found as mescaline.** Logging San Pedro powder, huachuma or
  Peruvian torch now finds mescaline's dose ranges and interaction warnings.
  Its line on Today lasts 6 to 14 hours, as a human study measured, longer at
  higher doses, and now shows how it builds up and wears off.
- **Syrian rue is in the reference.** It's an MAOI, so it carries the same
  interaction warnings as ayahuasca, and a reminder that the MAOI effect lasts
  longer than you feel it. It has timings but no dose figures, since it hasn't
  been dosed in human studies.
- **Ondansetron is checked with ibogaine.** Both lengthen the heart's QT
  interval, so taking them together is now flagged as dangerous.

## v0.34.5

- **Timings you've shared stay shared, from the phone too.** Suggesting your
  own timings or a missing substance from the phone could be forgotten if the
  phone put Field Notes to sleep as GitHub opened, or the computer wasn't
  answering just then, so Today asked about the same thing again a month
  later. The phone now holds on to it and tells your computer as soon as it
  can.
- **A reference update isn't your edit.** Timings you'd shared no longer show
  in Settings as "changed since you shared it" just because a newer dose
  reference added that substance. Only changes to what you typed count.

## v0.34.4

- **The phone app opens when your computer is off.** Reopening the Home
  Screen app while the computer was asleep or Field Notes was closed could
  leave a dark screen and then a blank white one. It now waits a few seconds
  for the computer and then opens the copy saved on the phone, so offline
  mode works from a fresh start, not only when the app was already open.
- **Fuller timings for zolpidem, kratom and 1,4-butanediol.** Their lines on
  Today now show how they build up, and for zolpidem and 1,4-butanediol how
  long they peak and wear off, instead of a flat block. Kratom's come-up is
  set by when its main alkaloid peaks in the blood in a human study.
  1,4-butanediol keeps its longer total, so its line doesn't end early.

## v0.34.3

- **Help getting your computer back.** When the phone says your computer
  can't be reached, there's now a Try again button, and "Should it be on?"
  lists what usually fixes it: turning Tailscale off and on, checking the
  computer is awake with Field Notes open, and closing and reopening the app.

## v0.34.2

- **The loading screen waits for your journal.** It used to lift as soon as
  the app appeared, so Today opened empty and filled in piece by piece. Now
  it stays until your entries, what's still active and the chart are ready,
  on the phone and the computer.
- **No white flash when the iPhone app opens.** Field Notes on your Home
  Screen now opens straight onto the loading screen, in your light or dark
  colours. To get it, remove Field Notes from your Home Screen and add it again
  from Safari; iOS only picks this up when the app is added.

## v0.34.1

- **Moments sit on the right line.** On the Today chart, the moments you add
  now sit on the line for a dose in the session you're in, the one you'd have
  been feeling most when you added it. Before, they could land on another dose
  still active from earlier in the day, or on a dose taken after the moment.
- **A loading screen on the phone.** While Field Notes loads, you see its name
  instead of a blank white screen, in light, dark or night colours to match.
  If it takes a while, it says to check that the phone is on your tailnet.
- **The substance box on the computer** now looks like the other fields when
  you log or edit a dose, instead of a plain white box.

## v0.34.0

- **Tag someone in a dose you already logged.** Open Edit dose, pick who to
  tag, and they get the dose when you save, with your changes. If they haven't
  answered an earlier tag of that dose yet, saving an edit updates it instead
  of sending a second one. Someone who already added it isn't sent it again,
  and you can see who's added it right on the dose.
- **Tagging on the computer.** The computer can now tag and be tagged too, the
  same as a phone: allow it under Settings → Devices & sync → Tagging, tag from
  Edit dose, and review or decline doses you were tagged in at the top of the
  journal. This works on the computer that is the server, and on one connected
  to someone else's server.

## v0.33.1

- **Shared suggestions stay shared.** Once you've suggested a substance or its
  timings to the reference, Today won't ask you about it again, even if you
  edit it later. An edited one still shows in Settings, marked as changed, in
  case you want to send the update.

## v0.33.0

- **A reviewed dose reference.** The dose figures are now the Field Notes dose
  reference: DoseWiki's, with substantial revisions. Errors in DoseWiki's data
  are fixed as it loads, such as dose ranges in mixed units or out of order, and
  durations longer than the whole experience. A dose is only ever compared with
  the ranges for the way it was taken. DMT, ketamine, heroin, oxycodone,
  mushrooms and DXM now use Erowid's figures, and pure psilocybin has its own
  entry in mg. Ibogaine is flagged with drugs that affect heart rhythm (QT) and
  with CYP2D6 inhibitors.
- **Field Notes asks about substances it doesn't know.** After you log a dose
  of something it can't place in a drug class, or has no timings for, the
  receipt asks once what kind of drug it is and how long it lasts. Your answers
  are saved to your substances and timings, so Stats, combination checks and
  Today use them. Skip it and it won't ask about that substance again.
- **Drug class and timings when adding a substance.** Adding one under Check
  now offers its drug class by its everyday name, and asks how long it lasts
  when the dose reference doesn't say.
- **SR-17018 is in the directory,** as an opioid for Stats and combination
  checks. Its oral timings are from the Field Notes maintainer's own use. It has
  no dose figures, because it hasn't been studied in people.
- **Suggest timings and missing substances.** Timings you entered yourself, and
  substances you added that the reference doesn't have, can be suggested back
  to Field Notes. It opens a prefilled GitHub issue in your own browser, which
  you can submit or not; Field Notes sends nothing itself, and shows you exactly
  what would be shared first, including any notes you wrote on a substance. Today
  asks at most once a month, only when there's something new, and you can turn
  that off.
- **Fix: blocks on Today.** A substance drawn as a block, like kratom, counted
  yesterday's dose in today's height, so two ordinary doses could be drawn at
  the heavy line while the label said strong. Only doses still felt count now.

## v0.32.0

- **Drug classes in Trends.** Trends in Stats has a new card on which drug
  classes your recent experiences had in them (stimulants, depressants,
  dissociatives and so on) and which have come up more or less often than in
  the period before. It counts experiences, not doses, so a night of redosing
  counts once. A class is only called "more often" or "less often" when the
  change is too big to be chance. With just a few entries, the card says
  nothing rather than guess.
- **Steady rhythms.** Something you do about once a week, once a month or every
  few months shows as a steady rhythm, read from the last year, even when the
  30-day view has only one or two of it. Tap a class to see its experiences.
- **Routine doses are no longer part of Trends.** Doses marked routine, like a
  daily prescription or the morning coffee, no longer appear in any trend.
  Before, they could make almost every entry look like a combination. They're
  still in the dose chart and the rest of Stats.
- **"Drug class" instead of "family"** in the Stats filter.

## v0.31.0

- **Everyone on a shared server can install updates.** If other people use
  your computer as their server, you can now let them install a Field Notes
  update from their own phones too. Turn it on in Settings on the computer,
  under "Let paired phones install Field Notes updates". It's off unless you
  turn it on. They follow the same rules you do: nobody can install while a
  trip report is live. If installing would lock someone's journal, only you
  can choose to install anyway.

## v0.30.3

- **After-effects now continue the arc.** The dotted after-effects line used to
  start back at the bottom of the chart, apart from where the solid line ended.
  It now picks up exactly where the solid line leaves off and eases down, so
  each arc reads as one smooth line.
- **A line no longer starts before its dose.** If you'd taken the same
  substance in the last two days, its line on Today was drawn flat along the
  bottom from that earlier dose, so it looked as if tonight's dose had started
  hours before you took it. Lines are now drawn only where something is
  counting.

## v0.30.2

- **A locked journal on the phone now asks for your password.** If you share a
  server and it restarted while your phone had entries waiting to send, the
  phone said "Your computer can't be reached" and never showed the password
  screen, so nothing could be sent. Now it shows the password screen, and
  everything that was waiting is sent once you unlock.
- **Doses logged as IM now get their arc.** "IM" didn't match the dose
  reference's intramuscular route (ketamine's is written "I.M."), so the dose
  had no timings or dose level and showed as "No duration data", even after you
  added your own timings. It now uses the reference's intramuscular figures,
  with your own timings filling any gaps.
- **IM doses are no longer drawn on IV timings.** When the reference has no
  intramuscular figures for something (morphine or hydromorphone, say), an IM
  dose used to borrow the IV ones, which start and end sooner, so the arc could
  end while the dose was still active. Now it shows "No duration data" and lets
  you add how long it lasts. Combination warnings count it for the longest
  duration the reference gives.
- **Clearer redosing and combination trends in Stats.** These cards now appear
  only when the change is unlikely to be chance, so a handful of entries in one
  period no longer produces a "trend". When one shows, every experience in both
  periods is drawn in two labelled rows, with the substance or dose count only
  on the filled ones, and tapping one shows it before opening it.

## v0.30.1

- **Fewer, more relevant interaction warnings.** When you log a dose, you now
  only see warnings about that dose. Pairs from earlier in the day, which you
  were already shown when you logged them, no longer come back each time.
- **"Good to know" notes only for doses that actually overlapped.** A low-level
  note is no longer shown when two doses only meet in the extra hour the app
  allows past each one's listed duration. "Use care" and "Higher risk" warnings
  still count that hour, so a loosely timed dose isn't missed.

## v0.30.0

- **Add how long something lasts.** When the dose reference has no timings for a
  substance (a prescription like Nurtec, say), tap it in the active-arcs chart
  and choose **Add how long it lasts**. Enter when it starts working, how long
  it builds up, peaks and wears off, or just how long it lasts in total. It's
  saved in your journal and used on the chart and in "Likely still active", on
  the computer and the phone. Your timings only fill gaps: where the reference
  has its own, those are used. Change or remove them the same way.

## v0.29.4

- **Smoother active arcs.** Lines curve through each dose tier instead of
  bending at it, and they round off where effects start and level out. The
  timings and amounts they show are unchanged.
- **Phone: tapping Journal while reading an entry** takes you back to the list.
- **Phone: the Stats button** now closes an open entry and shows your stats,
  instead of leaving the entry on screen.

## v0.29.3

- **Picking a substance suggestion no longer taps what's under it.** Choosing a
  name from the list could also press the button or field underneath it once
  the list closed.

## v0.29.2

- **"Likely still active" shows only what's active now.** The chart and list
  no longer bring back everything from the last two days. A substance counts
  while its effects are likely still felt; after-effects don't count, and drinks
  count while some are still being processed. The chart is centred on now, and
  the amounts and tier count only the doses still active, not yesterday's.
- **Device access turns back on, however often you switch it.** Turning it off
  left its connection point held open. After enough off-and-on cycles it
  refused to start again until the app was restarted.

## v0.29.1

- **Times use the 12-hour clock** (9:30 pm, not 21:30) everywhere the app
  shows one: entries, trip reports, Stats, the active-arcs chart, PDFs and the
  phone.
- **Prefer 24-hour?** Settings → **Clock** switches it, on each computer and
  phone separately. The time pickers you type into follow your system's clock
  setting either way.

## v0.29.0

- **Active arcs.** A chart shows what each substance is
  likely doing now, drawn from the dose reference's own timings, with a line for
  now. Each substance is one line: a top-up adds into it, so the line shows the
  dose you're carrying, and its height follows the reference's dose tiers.
  Under it, "Likely still active" gives each one's phase (coming up, peaking,
  winding down, after-effects) and when the next stage usually arrives. Never a
  countdown, and a line ending isn't an all-clear.
- **Tap a substance in the key** to see its timing range on the chart and what
  a redose means for it. For MDMA and stimulants, a second dose raises levels in
  your body more than it raises how it feels; for psychedelics it adds with
  diminishing returns; edibles arrive late, so a "didn't work" redose stacks.
- **"Likely still active" on Today, even without a live trip report.** Anything
  you've logged in the last two days that may still be active shows there, from
  any entry, with the chart a tap away. In a live trip report it's on the live
  card. **Check** lists it too, with a button that puts it into the combination
  check, ready for whatever you're thinking of adding.
- **Finished trip reports show their arcs,** with your moments on them: how the
  doses likely played out, next to how it actually felt.
- **Drinks stack and clear on their own scale,** at about one standard drink an
  hour. That's a rule of thumb, and many people clear more slowly.

## v0.28.2

- **The combination check knows a substance however you spelled it.** A dose
  logged as "3meo", "3meopcp" or "3-MeO" is now checked as 3-MeO-PCP, including
  entries you logged before this update. Until now, a name written another way
  could miss warnings, such as the one for a dissociative with alcohol.

## v0.28.1

- **Every substance shows up as you type.** A name you've typed in full stays in
  the suggestions, so 3-MeO-PCP no longer seems to vanish beside 3-MeO-PCPr, and
  LSD no longer disappears once you've typed it.
- **Hyphens and spaces don't matter.** "3meopcp", "3 meo pcp" or "2cb" finds the
  right substance, and is saved as it.

## v0.28.0

- **Unlock your journal with a PIN.** If you share someone's Field Notes server,
  you can set a 4 to 12 digit PIN in Settings on your phone and use it instead
  of your password when your journal locks. It works only on that device, turns
  off after five wrong tries, and turns off on all your devices if you change
  your password. Your password stays the real key: the server never keeps it.

## v0.27.3

- **San Pedro and peyote count as psychedelics,** however they're written
  ("San Pedro powder", "Peruvian torch", "huachuma"), in Stats and in the
  combination check.

## v0.27.2

- **A bigger substance box on phones.** It now matches the other fields, and
  tapping it no longer zooms the page in.

## v0.27.1

- **No more "stimulating" or "sedating" note on drinks.** Alcohol no longer
  carries a note on what that number of drinks tends to do. Its combination
  warnings and dependence notes are unchanged.

## v0.27.0

- **Tag someone in a dose.** When two people share a server and have both
  allowed it (Settings on your phone, under Tagging), either can tag the other
  in a dose, right after logging it or later from the dose itself. The other
  person sees it on Today, can change the amount, time or anything else, and
  adds it to their own journal, or declines. Only the dose travels: never the
  rest of your entry, and neither of you can see the other's journal. You see
  whether it was added or declined, nothing more. Waiting tags are kept only
  while the server is running. On phones for now.
- **Name suggestions as you type.** Substance fields suggest names from your
  own substances and the dose reference, street names included ("acid" offers
  LSD), on the phone and on the computer.

## v0.26.1

- **A spacing note that fits kratom.** Kratom's Stats now explains its own
  tolerance and dependence, and when its risks rise (mixing with alcohol,
  benzodiazepines or other opioids, and 7-OH products), instead of the
  general opioid note.

## v0.26.0

- **Stats or Talk in the phone's bottom bar.** In Settings on your phone,
  under Bottom bar, choose whether the last button opens Talk or goes straight
  to Stats. The choice is kept on that phone only.
- **Shorter wording.** The question about how you take a substance now just
  says "As needed", and Stats no longer shows the note about substances taken
  as needed or as routine.

## v0.25.0

- **Stats pays attention to the amount, not just the dose.** Each dose is
  shown as what it was logged as against the dose reference's ranges ("logged
  as a strong dose"), never as what you received, since potency is unknown.
  The calendar shades each day by its strongest dose, and microdoses are
  recognised on their own: an outline on the calendar, a lighter part of each
  bar, and stretches of microdosing noted below.
- **Kratom in mg and g is one series now.** Amounts in different mass units
  (mg, g, µg) are combined, and the reference's ranges show even when you log
  in a different unit from the reference's.
- **Say what form a dose was in.** Mushrooms can be dried, fresh, powdered or
  an edible, and kratom leaf powder, extract or a 7-OH product. Fresh
  mushrooms count as about a tenth of their weight in dried, and an edible by
  your own estimate in grams or mg of psilocybin. With no form chosen, dried
  is assumed. Capsules are counted by how much is in each, and you can save
  your usual capsules so you only enter that once.
- **What an amount tends to do.** For a few substances whose effects change a
  lot with the amount (kratom, DXM, diphenhydramine, ketamine), a dose
  carries a short note on what that amount usually does, and the combination
  check takes it into account. Ibogaine always carries a heart-rhythm caution.
  These only ever add to a warning; they never soften one.
- **Routine and as-needed doses.** If you take something at the same time most
  days, Field Notes may ask once whether it's part of your routine. For
  benzodiazepines, sleeping pills, gabapentinoids and kratom it may ask
  whether you take it as needed. Either way the doses stay in your journal,
  the combination checks and that substance's Stats; they just aren't counted
  as experiences. You can change this on the substance's Stats page. It never
  asks about alcohol, GHB or opioids.
- **Worth knowing.** When a pattern shows up that's linked to dependence or
  withdrawal (daily GHB, daily drinking, regular benzodiazepine or kratom use,
  and so on), a short note explains what it can mean. It shows once after the
  dose, then stays on that substance's Stats page. No scores or streaks.
- **Doses near bedtime.** Add your usual bedtime under Time of day to see which
  doses were taken within one half-life of it. You can also choose to be asked
  how you slept each morning, and compare nights after a dose near bedtime
  with other nights. Both are off until you turn them on.

## v0.24.0

- **Tap a chart in Stats to see what's behind it.** Tap a day on the calendar
  to see that day's experiences, a bar to see that week's or month's, or an
  hour under Time of day to see the experiences with a dose then. Each one
  opens straight into the journal. The Trends charts work the same way,
  including the dots on Time between and Amount per experience. On Amount per
  experience, a tap now shows the experience first instead of leaving Stats
  straight away.

## v0.23.2

- **Drinks logged by name count as alcohol.** Logging "Beer", "wine", "vodka",
  a "shot" and so on is now treated as alcohol, so mixing it with a benzo,
  opioid or other depressant gets a warning, and it shows up under
  depressants in Stats.

## v0.23.1

- **What your phone saves offline is better protected.** The first time
  something is saved on your phone to send later, the app asks the browser to
  keep its storage even if the phone runs low on space. On Android with the app
  on your home screen, this is usually granted without asking.

## v0.23.0

- **Gentler warnings once a dose is wearing off.** If two substances only
  overlap after one of them is past its peak, the warning now says so ("past
  its peak by the time these overlapped… it is fading, not gone") above the
  usual advice. Some combinations always get the full warning: anything rated
  dangerous, anything with an MAOI, two serotonergic drugs, and a stimulant
  with an opioid, benzo or GHB-type sedative, where the stimulant wearing off
  is the risk.
- **Quick logs check timing.** A quick log is now checked against each dose at
  the time it was actually taken, not against everything from the last 12
  hours.
- **Clearer GHB warnings.** Stimulant warnings about GHB or GBL no longer call
  it "the opiate".
- **Shorter Trends intro.**

## v0.22.2

- **Save or share an experience as a PDF.** To send a trip report to someone:
  on your phone, open the entry, tap ⋯ and choose **Share as PDF** (straight
  to Messages, Mail or AirDrop where your phone offers it, or download it); on
  the computer, **Save as PDF…** on the entry. The title, times and doses are
  always in it, and you choose whether to include intention and setting,
  moments, the write-up and the rating. The timeline shows each dose and
  moment with its time and T+ from the first dose. It uses real names, even in
  discreet mode, and it works on the phone without a connection too.

## v0.22.1

- **Settings on your phone.** The gear next to Help now appears on the owner's
  phone too, not just for other people on the server. In it:
  - **Pair and un-pair your devices from the phone.** It asks for your
    journal's password first, or, if your journal isn't encrypted, a phone PIN
    you set in Settings on your computer (Devices & server). After 5 wrong
    tries it waits 15 minutes. Someone holding your phone can see your devices
    but can't add or remove one without it.
  - **Discreet mode** for this phone.
  - **What the phone keeps** for when your computer is away, with a button to
    clear it. Entries still waiting to be sent are never cleared.
  - **Updates:** which version your computer is on, and installing a new one.
  - **The Home Screen link**, to pair the Home Screen app.
- **Street names are saved as the substance.** Logging "acid" saves LSD, and
  "dexamp" saves Dextroamphetamine, with a note under the field and a tap to
  keep your own wording. Only whole names count, never one- or two-letter ones
  like "L" or "K", and your own substances always come first.
- **Stats counts both spellings as one.** Doses you logged before under a
  street name now join the same history, Trends included. Nothing in your
  journal is renamed.
- **Only the experiences you'd reflect on ask for a write-up.** An ended
  experience asks when it has a psychedelic, an empathogen like MDMA, a
  dissociative like ketamine, or something the app can't place. An entry with
  only alcohol, a stimulant like dexamp, or a sedative like 14b no longer
  shows up under "To write up", unless it's part of a trip that also has a
  psychedelic. You can still write up anything, and "Doesn't need one" still
  works everywhere. This applies to entries you've already logged.

## v0.22.0

- **The phone works when your computer can't be reached.** If the computer is
  asleep, off, or out of reach, the phone page still opens, and:
  - **Check and Look up answer on the phone**, using the same combination
    checker your computer runs, over a copy of the dose reference the phone
    saves while it's connected. Anything it can't check (a substance you added
    yourself, or one not in the reference) is named, never passed over quietly.
  - **New doses, moments and entries save on the phone** and are sent to your
    computer, in order, as soon as it's back. A dose logged offline is still
    checked against what else you've taken. A note at the top says how many are
    waiting; anything your computer turns down stays there to send again or
    discard.
  - Editing, Stats and Talk wait for the computer, and say so.
- **What the phone keeps:** entries waiting to be sent (deleted as your
  computer confirms each one), the experience in progress, and the last day's
  entries by substance and time, for the offline check. Your own substance
  catalogue stays on your computer.
- Opening the server's address without `/m` now goes to the phone page.

## v0.21.7

- **"Experience", not "session".** The app now talks about experiences
  throughout, including Stats.
- **Trends, under Stats.** Compares the last stretch of time with the one before
  and lays out what changed, each with a small chart: how often (the headline),
  time between experiences of one substance, amount per experience, redosing
  and combinations. A trend only appears once each period has at least three
  experiences. It describes, never judges. For psychedelics, a rising amount
  carries a note that starting low and working up gradually is a common way to
  work with them.
- **MDMA with a psychedelic is its own note.** MDMA acts as an empathogen
  rather than a plain stimulant and tends to soften a psychedelic's anxiety, so
  the advice for that pairing now says so, while still covering heart rate,
  temperature and serotonin.
- **5-MeO-DMT dose ranges corrected.** Oral and the duplicate inhaled route are
  gone (it isn't orally active). Smoked and insufflated ranges come from
  Erowid, and there are intramuscular ranges. The lookup says where the figures
  come from.
- **Log alcohol in drinks and cannabis in hits.** One drink is one standard
  drink, with quick picks for a beer, a glass of wine and a shot; a mixed drink
  counts its shots. Smoked or vaped cannabis defaults to hits, which are never
  compared against mg ranges. Pasted trip logs understand "2 beers", "a shot of
  tequila" and "3 hits".
- **Phone: the current tab is easier to see.** The active tab sits on a tinted
  pill in the bottom bar.
- **Steadier update check from the phone.** A failed update check can no longer
  leave the phone stuck on "checking".

## v0.21.6

- **Combination warnings are quieter and more useful.** Each one is a single
  line with an icon and the substances involved. Tap it for what the risk is and
  what lowers it: spacing, amounts, cooling down, who to have with you.
  Repeated warnings with the same message show once, naming every pair.
- **Warnings look at timing.** Two doses only count as a combination if both
  were active at the same time, by how long each lasts.
- **No more "get help now" over what you've logged.** A risky combination is a
  note to read, live or past, never an emergency banner: what was taken can't
  tell anyone how you're doing. If something you write in Talk sounds like it
  might be urgent, the app offers the people who can help, calmly, and Help is
  always one tap away.
- **MDMA with mephedrone is now "use care"** rather than "dangerous": the risk
  depends heavily on the amounts and how close together they're taken.
- **Fewer false matches, one real one added.** Warnings about the 5-MeO
  tryptamines no longer fire for DMT. 1,4-butanediol now gets GHB's
  interaction warnings (it becomes GHB in the body), and rilmazafone is
  recognised as a benzodiazepine.

## v0.21.5

- **Pasting a trip log gets the times right when it has no am/pm.** A log
  written as `5:30 … 12:30, 1:15` is no longer read as starting in the morning
  with a twelve-hour gap after noon. The preview asks whether the first line was
  am or pm (guessing from a time next to the date, if there is one).
- **A line with several doses becomes several doses.** `150mg MDMA, zofran` and
  `100ug LSD + 5g mushrooms` are one dose each, so nothing is dropped and each
  one gets its interaction check.
- **Other people's doses are kept, as theirs.** Lines like `40mg DMT - Sam`,
  `Alex 40mg dmt` or `2C-D (11 Alex 6 Sam)` are recognised. The preview asks
  which one is you; yours are logged as doses, everyone else's as notes on the
  timeline.
- **What you wrote after the log becomes the write-up**, instead of being stuck
  onto the last line.
- **Routes are filled in more sensibly.** "rectal", "IM" and the like no longer
  end up in the substance's name. A dose with no route written takes the route
  of the same substance earlier in the log, then the one you usually log it
  with, and DMT and ketamine are no longer assumed to be swallowed (DMT stays
  oral if the log mentions an MAOI).
- **More names recognised:** 4mmc / 4-MMC / meph / m-cat (mephedrone), 14b /
  1,4b (1,4-butanediol) and dexamp (dextroamphetamine). `11:30ish` reads as a
  time.
- **End trip report**, and **Start a trip report** on the desktop's empty
  journal.

## v0.21.4

- **A calmer Today screen on the phone.** Today now has one big **+ Log a
  dose** button instead of a stack of four. Starting a live trip report,
  logging a past session, pasting a trip log and writing a journal note are
  all under the **＋** button, which now says **New** so it's easier to spot.
  With an empty journal, Today also offers **Start a live trip report**.
- **"Live session" is now "live trip report"**, on the phone and the desktop,
  and **End session** is now **End trip report**.
- **＋ New offers Add a moment** while a live trip report is going.
- Recent on Today shows six entries instead of four. The Home Screen tip moved
  below it.

## v0.21.3

- **Settings is split into sections, so less scrolling.** A row at the top
  switches between **General** (updates, the Companion, discreet mode, the
  startup disclaimer), **Devices & sync**, **Data & privacy** (encryption,
  backup, Obsidian vault sync, erase & uninstall) and **Feedback**. The server
  button in the header and "Set up your phone" open straight to Devices & sync.

## v0.21.2

- **Settings puts what you reach for first at the top.** Check for updates comes
  first, then using another computer as your server, then Devices & server
  (paired devices, people, Server Mode). The Companion switch moved down, after
  Obsidian vault sync.

## v0.21.1

- **Install a server update from your phone even when someone else's journal is
  unlocked.** Before, the phone just said to install it at the computer. Now it
  says whose journal the restart would lock and offers **Install anyway**. They
  unlock it again from their phone afterwards. It still won't let you if
  someone else has a session going and has used Field Notes in the last two
  hours: wait until they've ended it. A session nobody has touched for longer
  than that doesn't hold the update up.

## v0.21.0

- **Phone access without installing Tailscale on your computer.** Tailscale is
  now built into Field Notes. In Settings → Devices & server, press **Connect**
  and sign in to Tailscale in your browser (with Google, Apple, Microsoft or
  GitHub; signing in creates an account if you don't have one). Then install
  Tailscale on your phone, sign in with the same account, and scan the code.
  Your computer shows up in Tailscale as "field-notes". Tailscale can see which
  of your devices are connected, never what's in your journal, and Field Notes
  turns off Tailscale's log uploads.
- **Already using the Tailscale app on this computer?** Nothing changes: your
  phone keeps working at the same address. You can switch to the built-in one
  in Settings whenever you like (your phone then needs its code scanned again).
- **Clearer messages on the phone when it can't connect.** It now says what to
  check: that Tailscale is on and signed in with the same account as your
  computer, or that Field Notes is open on the computer.
- **The Companion is now optional and off on new installs.** Turn it on in
  Settings if you want it; it needs a separate download. The interaction
  checker, dose reference and crisis resources never used it and work the same.
  If you already use the Companion, it stays on.

## v0.20.2

- **Spacing guidance in Stats.** The Spacing card for psychedelics,
  entactogens, dissociatives, cannabinoids, opioids and depressants now shows
  what harm-reduction sources usually say about time between uses, with the
  reason. For example: psychedelic tolerance mostly fades in 3 to 7 days; a
  month or more between MDMA sessions, with three months widely recommended;
  after a break from opioids, start lower. It shows on a substance's card too.
  It's reference text only, and never compares your own gaps to it. In
  discreet mode it's hidden, since it names substances.
- **Pasted text that's full of %20 now reads normally.** Some apps copy text the
  way it looks inside a link ("I%E2%80%99ve%20been..."). Pasting a trip log
  turns that back into ordinary words, even when only part of the paste was like
  that. A log that just mentions "50%" is left as you wrote it.
- **The date at the top of a log is used.** If your log starts with a line like
  `Date: 02-28-2026 12:30pm` or `Saturday, February 28, 2026`, the import picks
  that day for you instead of guessing today or yesterday, and says it did. You
  can still change it before saving.
- **A time on its own line, with the words underneath, now works.** Writing
  `12:30pm` on one line and `20mg 2C-D after breakfast` on the next is read as a
  dose at 12:30, the same as if it were all on one line.

## v0.20.1

- **Pasted text that's full of %20 now reads normally.** Some apps copy text the
  way it looks inside a link ("I%E2%80%99ve%20been..."). Pasting a trip log
  turns that back into ordinary words, even when only part of the paste was like
  that. A log that just mentions "50%" is left as you wrote it.
- **The date at the top of a log is used.** If your log starts with a line like
  `Date: 02-28-2026 12:30pm` or `Saturday, February 28, 2026`, the import picks
  that day for you instead of guessing today or yesterday, and says it did. You
  can still change it before saving.
- **A time on its own line, with the words underneath, now works.** Writing
  `12:30pm` on one line and `20mg 2C-D after breakfast` on the next is read as a
  dose at 12:30, the same as if it were all on one line.

## v0.20.0

- **More than one person on one server.** Someone you live with can now use
  your Field Notes server with a journal of their own. In Settings → Devices &
  server → People, add them by name and let them scan the pairing code. Their
  phone asks them to choose a password, and their journal is encrypted with it.
  Nobody else who uses the server can see it, and you can't read it either: the
  People list shows their name, how many devices they have and whether their
  journal is locked, never their entries.
- **Their password, their choice.** Your server never stores their password
  unless they turn on "Keep my journal unlocked on this server" on their own
  phone. Otherwise a restart locks their journal until they type it again.
  Help and the combination checker still work while it's locked. A forgotten
  password can't be reset by anyone, so the phone says so when they choose it.
- **Their own backups and password.** From their phone's settings they can
  download a backup of their journal, still locked with their password, and
  change that password. A week after choosing it, their phone reminds them
  once that a backup is the only way back if they forget it.
- **Their own devices.** From their phone's settings they can pair another
  device of theirs or un-pair one. You can also pair a replacement for them
  from the desk if they lose a phone, or remove them, which deletes their
  journal after you type their name.
- **Nothing changes if it's just you.** Your journal, your devices and your
  phone work exactly as before. Only you can install updates from a phone, and
  an install waits if someone's journal would lock because of it.

## v0.19.0

- **Stats by drug family.** A new row above the substances lets you pick
  Psychedelics, Entactogens, Dissociatives, Stimulants, Depressants, Opioids or
  Cannabinoids, and the whole page narrows to it: days since the last one of
  any kind, sessions and doses, spacing across the family (LSD then mushrooms
  nine days later counts as nine days), which substances it was, and the
  calendar, charts and combinations for just that family.
- **How substances are sorted.** Your own catalogue comes first, so you can
  always correct one. Then the DoseWiki reference, using its main classes only,
  so MDMA counts as an entactogen and a stimulant but not as a psychedelic.
  Then Field Notes' own name matching, for things the reference leaves out,
  like alcohol, GHB and nitrous. Anything it can't place goes under Other.

## v0.18.1

- **A few desktop buttons had no style.** "Pair", "Stop publishing to my
  tailnet", "Show QR code", "Copy link", "Check for updates" and others in
  Settings showed as plain white boxes after the redesign. They're outlined
  pills now, like the rest.
- **Less explaining on the phone's Today screen.** The line under "Log
  something you took" is gone; the buttons say it.

## v0.18.0

- **Pasting a trip log from some apps showed "%20" everywhere.** Text copied as
  part of a link now turns back into normal words when you paste it or press
  Read it. A log that just mentions a percentage is left alone.
- **"Couldn't read the clipboard" is no longer a red error.** When a browser
  won't let Field Notes read the clipboard, it now says how to paste into the
  box instead, in ordinary text.
- **A cleaner, quieter look.** On the desktop, content now sits directly on the
  page instead of inside cards, with a thin bar at the top of each view for its
  actions (Paste a log, Import, Note, Session, + Dose). The sidebar is smaller
  and quieter, and the journal is grouped by month with the date on the left.
  On the phone, sections are divided by lines instead of floating as cards, and
  headings are smaller. The live session screen, Help, + Dose and + Moment
  keep their size.
- **Buttons look like buttons.** Every button is now a rounded pill, and cards,
  sheets and text boxes stay rectangles, so anything you can tap is recognisable
  by its shape, even on the dim red screen. Main actions are filled; the rest
  are outlined instead of a block of colour that blended into the card.
- **+ Dose leads.** In a live session, + Dose is the one filled button and
  + Moment is outlined beside it, the same size and in the same place. Both are
  a little smaller to look at, but take a tap just as easily as before.
- **A softer accent colour**, a muted violet that sits with the warm colours
  instead of the old cool blue. Green, amber, red and Help's cream keep their
  meanings.
- **"Open session ›"** on the live card is now a simple link, so the card shows
  the session first and the buttons second.

## v0.17.0

- **Setting up your phone, step by step.** Settings → Devices & server now has a
  checklist that ticks itself off as you go: install Tailscale, sign in, turn on
  HTTPS for your tailnet, turn on device access, publish, and pair your phone.
  The next step always says exactly what to do, with a button that does it or
  takes you there. It re-checks when you come back from Tailscale.
- **First steps** on an empty journal: how to log, that combinations are checked
  as you log, where Get help is, and how to get Field Notes on your phone.
  Dismiss it any time; it goes away by itself once you've logged something.
- **Writing on the phone keeps your intention in view.** With the keyboard up,
  the write-up box now shrinks to fit, so the heading and "You set out to: …"
  stay on screen above it instead of scrolling off the top.
- **A real Home Screen icon.** Field Notes added to a phone's Home Screen now
  shows the notebook icon instead of a letter "F". If you added it before, remove
  it and add it again to pick up the icon.

## v0.16.1

- **Run from the menu bar.** For a computer that serves your journal, Settings →
  Server Mode has a new option: **Run from the menu bar instead of the Dock** (on
  Windows and Linux, the system tray instead of the taskbar). Field Notes then
  lives as a small notebook icon next to the clock, closing the window keeps it
  running so your devices can still reach it, and Open and Quit are in the
  icon's menu. When it opens at login, it starts without a window.
- **"Publish to my tailnet" no longer freezes the app.** If Tailscale needs
  Serve or HTTPS approved for your tailnet first, Field Notes now says so and
  gives you a button that opens the approval page. Before, the window froze while
  Tailscale waited for an approval you couldn't see. Any Tailscale step that
  hasn't answered after 15 seconds is now stopped, with a message.
- **The window appears straight away when you open Field Notes.** Your journal
  opens in the background behind "Opening your journal…". If it can't be opened,
  you'll see why instead of a Dock icon that keeps bouncing.

## v0.16.0

**Safety fixes**

- **Warnings now show during a live session on the desktop.** Combination
  warnings and safety prompts appeared on the page underneath the live session
  screen, out of sight. They now appear right under the session's title.
- **The phone's elapsed time keeps up.** "now T+…" on the live session card now
  updates every 30 seconds, and straight away when you unlock the phone.
- **Help stays on screen on the phone** while you scroll, clear of the clock and
  battery. **Get help now** on the desktop starts with "If someone is in danger,
  call your local emergency number now," and only closes when you press Close.

**During a session**

- **When was the last dose?** A live session shows it in large type: "Last: LSD
  100 µg · 1h 12m ago". On the phone, logging the same substance again shows how
  long it's been since the last one.
- **Undo a dose you just logged**, from the "Saved" message on the phone or next
  to "Logged" on the desktop's live session screen.
- **Moments without typing.** Tap how it is (Coming up, Peaking, Calm, Anxious,
  Nauseous, Need water, Coming down) and that's a moment.
- **Dim (red) screen.** True black with red text, easier on your eyes in the
  dark. On the phone it also keeps the screen from locking; turn it on from the
  live session card or when you start a session. On the desktop it's the **Dim
  (red)** button on the live session screen.
- **Ending a session is harder to hit by accident.** It sits apart from logging
  and Help.

**A calmer look**

- **Warmer colours on both the desktop and the phone**, with fewer boxes: the
  journal is a list with dividers rather than cards inside cards, and buttons and
  chips are quieter.
- **The desktop has a sidebar** with the same places as the phone, each with an
  icon: Journal, Stats, Check and Talk, then Settings and **Get help** at the
  bottom. A narrow window folds it back into a row.
- **Substance Log is now part of Stats**, as "Every dose, by substance".
- **Check a combination** on its own, at the top of Check: type two or more
  substances and see what the interaction checker says, without logging anything.
- **Report a bug** moved into Settings.

**Reflection**

- **"What's your intention?"** Starting a session asks, if you want to say. The
  write-up later opens with "You set out to: …", and the rating comes after it.
- **Not every session needs a write-up.** Mark one with **No need** in the
  phone's write-up list, **Doesn't need one** on the entry, or tick **This one
  doesn't need a write-up** when you end it. You can undo it any time.
- **Gentler reminders.** "Add a write-up when you're ready", in quiet text,
  replaces the orange "No write-up yet".

**Privacy and tone**

- **Discreet mode.** Turn on **Offer discreet mode** in Settings on the computer
  that holds your journal. An eye button then appears next to **Help**, there
  and on paired phones. Tap it to swap substance names for stand-ins like
  "Substance K7" and hide entry titles and previews in lists. Each device
  decides when to hide; nothing in the journal changes.
- **Help looks like help.** It has its own warm colour, so it no longer looks
  like Delete or a warning. On the desktop the tab is now **Get help**.
- **Red is only for real danger.** Delete is a plain button until you confirm.
  Warnings say "Known dangerous" or "Use care", and a heavy dose is marked
  "above the usual strong range" in amber.
- **Stats wording:** "days since last session", "Days with a session", "One gap
  so far", and years on the dose chart when the range crosses a year.
- **The desktop uses the same words as the phone:** session, moment, write-up
  and journal note.
- **New type.** Everything you read at a glance (doses, times, buttons) is set
  in Atkinson Hyperlegible, designed by the Braille Institute so that look-alike
  characters such as I, l and 1, or O and 0, can't be mistaken. Your intentions,
  write-ups and moments are set in Literata, a serif made for long reading on
  screens. Both are built into the app; nothing is downloaded.

## v0.14.3

- **Fixed: "All" in the phone's Journal now shows everything.** After picking
  a substance, tapping **All** kept showing only that substance. Now **All**
  clears the substance pick, and so does **Journal notes**, since notes don't
  have doses. **Sessions** and **No write-up** keep it, so you can still ask
  for, say, LSD sessions you haven't written up yet.

## v0.14.2

- **Fixed: Stats now shows only the substance you pick.** Picking a
  substance used to change the dose chart and spacing, but the totals,
  sessions per month, calendar, "taken together" and time of day kept
  showing everything. Now the whole page follows your pick. Choose **All**
  for the overview of every substance.
- **Fixed: one substance logged as "ug" and "µg" showed up twice** (for
  example "LSD · ug" and "LSD · µg"), and a dose could be missing from the
  chart. Micrograms are one unit however they're written, so they're one
  series now.

## v0.14.1

- **Maintenance release.** Internal code tidying with no change to how the app
  works or to your journal. Nothing to do after updating.

## v0.14.0

- **Fixed: the combination check flagged safe-sounding pairs as dangerous.**
  Some substances have one-letter street names in the dose reference (LSD is
  also "L", MDMA "E" and "X", ketamine "K"), and the check treated any name
  that *contained* one of those letters as a match. So "Lithium" matched LSD,
  and LSD with mushrooms came up as "dangerous: high seizure and psychosis
  risk", which is lithium's warning. Matching is now by whole words, which
  removes hundreds of false warnings across the reference and catches some
  real ones the old check missed (for example, "Stimulants" now matches
  substances listed as "Stimulant (mild)"). Warnings about tramadol also now
  apply to O-desmethyltramadol, its active form. If you'd learned to ignore a
  warning that kept coming up, it's worth looking again at what's flagged now.
- **Stats.** A new page, on the desktop and in the phone's Journal tab, laid
  out from what you've logged: each dose over time against the reference's
  light, common and strong ranges; days since you last took something and the
  usual gap between sessions; how often, by week or month; a calendar; what
  you've taken together; and time of day. It describes, it doesn't judge:
  there are no streaks, scores or warnings. **Hide substance names** swaps
  names for letters if you're sharing your screen, and every chart can be
  shown as a table.
- **Changing a time no longer opens a calendar.** Every date and time is now
  two fields, a date and a time. On iPhone and on a Mac, tapping the time
  opens only a time picker.
- **Check for updates yourself.** Settings has a **Check for updates** button
  that tells you whether you're up to date.
- **Update your server from your phone.** When the computer your phone
  connects to has an update waiting, the phone's Today tab says so. If you
  turn on **Let paired phones install Field Notes updates** in Settings on
  that computer, the phone can install it too. The computer restarts and the
  phone reconnects by itself. It's only offered when the computer can come
  back without anyone at it (device access turns on at launch, and an
  encrypted journal can unlock itself), and never while a session is open.
  It's off until you turn it on.
- **Pasting a trip report with T+ times is more reliable.** Times that can't
  be read now fall back to the start of the session instead of being saved as
  text, and a report with no real date is placed on the start you choose.
- **Fixed:** in Settings, the Server Mode checkboxes sat far away from their
  labels.

## v0.13.3

- **Fixed: "Sync journal to server" could copy entries twice.** If the server
  already had an entry — written on both computers, or copied by an earlier
  sync the laptop had lost track of — syncing sent it again. Now every entry
  waiting to be synced is checked against the server's journal first, and one
  that's already there is skipped. The sync tells you how many it skipped.
- **Duplicates are cleaned up.** The first time Field Notes opens after this
  update, it removes entries that are exact copies of another one, keeping the
  original. Every sync also clears exact copies from the server afterwards. Only
  true copies are removed — an entry with anything of its own, even one more
  dose or one changed word, is always kept.
- A sync that lost the connection partway through, and couldn't take its
  half-copied entry back off the server, now removes it at the start of the
  next sync.

## v0.13.2

- **Capsule and pill are now units**, alongside mg, µg, g, ml and tab. A pasted
  log that says "2 capsules" or "1 pill" keeps that unit instead of turning it
  into "tab".
- **The unit follows the substance.** Picking LSD or another lysergamide
  (1P-LSD, AL-LAD, ALD-52 and the rest) switches the unit to **µg**. Picking
  psilocybin mushrooms (or shrooms, truffles) switches it to **g**. Before,
  both stayed on mg, which is a thousandfold off. If you've logged the
  substance before, the unit you used last time still wins.
- **Fixed:** on the desktop, the light/common/strong hint never showed for LSD
  and other microgram substances, because the reference writes "ug" and the
  form writes "µg".

## v0.13.1

- **The phone app now works from your iPhone's Home Screen.** iPhone keeps a
  web app saved to the Home Screen separate from Safari, so a phone paired in
  Safari opened the saved app to a "Not paired" screen with nothing to do. Now
  the Home Screen app lets you paste your pairing link to pair it once. In
  Safari, a card offers **Copy link for the Home Screen app** so you have the
  link ready. It's a key to your journal, so paste it straight in and don't
  keep it anywhere else.

## v0.13.0

- **Paste a trip log, on the phone or the desktop.** Copy a log from anywhere —
  a notes app, a message — and paste it in (**＋ → Paste a trip log** on the
  phone, **Paste a trip log** in the Journal on the desktop). Lines like
  `8:43am - 35mg mesc`, `22:10 nothing yet` or `T+1:30 peak` become the
  timeline, with doses recognised — street names included ("mesc", "molly",
  "ket") — and times past midnight kept in order. You see every line before
  anything is saved, and can fix any of it. It's read on the device, with no
  AI involved, and every dose gets the usual interaction check.
- **A phone app that's easier to find your way around.** Five tabs — Today,
  Journal, **＋**, Check, Talk. Everything new starts from **＋**: log a dose,
  start a session, log a past session, paste a log, or write a note.
- **Log a past session properly.** Say when it started, then add what you took
  and what happened — each new line starts just after the last, so there's
  almost no fiddling with times — and finish with when it ended, a rating and a
  write-up.
- **Reading back is easier.** The journal is grouped by month, searchable, and
  filterable by substance or by entries still waiting for a write-up. An entry
  reads like a page: the facts, the timeline with T+ times, intention, setting,
  write-up.
- **Editing happens where your thumb is.** Tapping any line opens its editor at
  the bottom of the screen, not somewhere below the fold. Doses can now be
  renamed, not just re-timed.
- **Help on every screen.** A Help button in the corner shows emergency and
  support lines, even when the phone can't reach your server. And when a dose
  makes a session's combination dangerous, the phone now says so the way the
  desktop does.
- **Harder to lose something by accident.** Deleting waits a few seconds with
  **Undo** instead of asking "are you sure?", and Delete sits well away from
  Save.
- **Fixed:** amounts typed with a comma ("1,5") were silently dropped — they're
  now saved as 1.5. Phone numbers in the emergency list dialled the wrong number
  when the entry listed more than one. The same interaction warning could show
  twice. The phone's layout now clears the notch and the home indicator, and
  follows your light/dark setting.

## v0.12.0

- **Keep your journal on one computer, and use it from all of them.** A
  computer that stays on — a desktop at home — can now be your Field Notes
  server. Your laptop connects to it over Tailscale and reads and writes the same
  journal, and your phone pairs with it the way it always has. Settings →
  **Devices & server** on the server, **Use another computer as your server**
  on the laptop.
- **Bring your existing journal with you.** Once the laptop is connected,
  **Sync journal to server** copies the entries it already had — doses,
  timelines, write-ups and any substances you added — to the server. They stay
  on the laptop too, and syncing again only copies what's new.
- **Every device has its own key, and pairings survive a restart.** Pair each
  device with a name ("Phone", "Laptop"), see when it was last active, and
  un-pair one without touching the others. Restarting Field Notes no longer
  means re-scanning the QR code.
- **Server Mode: a server that looks after itself.** Optional, for the computer
  that is the server: turn device access on whenever Field Notes opens (on the same tailnet
  address as before, so nothing needs re-pairing), open Field Notes at login,
  and — if your journal is encrypted — save the password in the system keychain
  so it unlocks on its own after a reboot. Settings explains the trade-off
  before you choose it.
- **Losing the connection doesn't lose a dose.** If the laptop can't reach the
  server, new sessions, doses, timeline notes and ending a session save on the
  laptop and are sent, in order, when it's back — the header says how many are
  waiting. The interaction checker and crisis resources keep working on the
  laptop meanwhile, against the session as it stands. Editing and deleting wait
  for the connection, so two copies can never disagree.

## v0.11.5

- **Logging a dose is now the shortest path, on the desktop too.** The Journal
  header leads with **+ Dose**: a substance, an amount, and roughly when. That's
  the whole entry — no session to start or end, nothing to write up. The phone's
  version of the same thing got the same treatment.
- **Fewer taps to get there.** Substances you've logged recently are one tap.
  So are the times you actually reach for — **Now**, **1h ago**, **3h ago**,
  **Last night** — and they fill the date field rather than replacing it, so you
  can always see the exact time being saved and nudge it. The unit and route are
  remembered per substance, so cannabis stops asking you to change "mg" to "g"
  every time.
- **Log it now, write it up later.** After saving, **Add notes to it** opens the
  entry with the write-up ready to type into, and entries that don't have one yet
  are marked "no notes yet" in the journal, so nothing quietly stays unfinished.
  Everything else about the entry — times, rating, more doses — can still be
  edited afterwards, from either screen.
- **A second substance goes in the same entry.** **Log another into it** adds to
  what you just logged rather than starting a separate entry. That's how the
  evening reads back, and it means the interaction checker sees the two together.
- **The checker doesn't go quiet on a quick log.** An entry with a single dose has
  nothing to compare against, so anything else you logged within twelve hours
  either side is checked against it too.

## v0.11.4

- **Log something you took, without writing a trip report.** The phone's Now
  screen now opens with a one-shot form: substance, amount, route, and when you
  took it. That's the whole entry — no session to start, none to remember to
  end, nothing to write up. The time defaults to now, so it's four taps for
  something you just took, and you can set it back to any day you're catching up
  on. It lands in your journal named after the substance, and the interaction
  checker still runs against anything else you logged around the same time.
- **Fix a past entry from your phone.** Entries in the Journal used to be
  read-only there — you could read one back and rename it, and that was all.
  Now you can tap any dose or note in it to correct it (including the time,
  which was previously desktop-only), add a dose or a note you forgot at the
  time it happened, and open **Edit entry** for the title, the start and end
  times, the rating, and the write-up — or delete the entry. So a quick log can
  become a full entry the next morning, if you want it to.
- **The phone's timeline reads in order.** Doses and notes were listed in two
  groups; they're now interleaved by time, like the desktop's.

## v0.11.3

- **Sessions name themselves.** Starting a session from your phone gave you
  nowhere to type a title, so it landed in the journal as "Untitled" and usually
  stayed that way. Now an untitled session takes the name of the first substance
  you log into it — so a session you started one-handed in the dark shows up as
  "ketamine" rather than "Untitled". Only the first dose names it, a title you
  typed yourself is never overwritten, and you can still rename anything at any
  time by tapping its title on the phone or editing it on the desktop.
- **A title field when you start a session on the phone.** Optional — leave it
  blank and the naming above takes over.

## v0.11.2

- **Phone access no longer takes over a port another app is using.** If something
  else on your computer is already published to your tailnet — a chat interface, a
  media server, anything using `tailscale serve` — Field Notes now publishes
  alongside it on a free port instead of quietly replacing it. Previously it
  claimed the standard HTTPS port whatever was already there, which took the other
  service off your tailnet without saying so.
- **The pairing QR code now points where the portal actually is.** When Field Notes
  publishes on a different port, the QR code and the address shown on screen carry
  that port. Before, they always showed the standard address, so on a machine
  running other services the QR could send your phone to the wrong app entirely.
- **Turning phone access off only turns off Field Notes.** It now retracts its own
  connection and nothing else. Before, it switched off the standard port
  unconditionally, which could take down an unrelated service while leaving the
  journal published.

These only affect computers running other tailnet services alongside Field Notes;
if it's the only one, nothing changes.

## v0.11.1

- **Top-bar tidy-up.** The menu is reordered into a more natural flow — Journal,
  Substance Log, Substance Directory, Companion, Settings, then Emergency
  Resources and Report a bug at the end. The old "Substances" reference tab is now
  labelled **Substance Directory** so it's clearer what it is, and the "Report a
  bug" button lost its emoji so it sits cleanly alongside the rest.

## v0.11.0

- **Logging a past experience is now a first-class option.** The "+ Session" form
  has a **"This already happened"** checkbox — tick it and you get an end-time
  field, and the session is saved as a finished trip (not an ongoing one) rather
  than having to start a live session and backdate it. Doses you add to a
  finished session default to when it happened instead of "now", so writing up an
  old trip doesn't mean fixing every timestamp.
- **A "Report a bug" button now lives on the top bar**, so filing a bug or feature
  request is one click from anywhere instead of buried in Settings. It opens the
  same prefilled GitHub issue in your browser — nothing leaves your journal.

## v0.10.2

- **This update prompt now tells you what changed.** Until now it only showed a
  version number; from here on it shows the actual list of what's new — the notes
  you're reading. (You're seeing this because you updated *to* the version that
  added it, so this is the first time it appears.)
- **The app now checks for updates on its own while it's open**, every few hours,
  so a machine left running for days still finds out about a new version without
  being restarted. The check is silent — you'll only ever notice it when there's
  actually something new.

## v0.10.1

- **You can see when your phone has paired.** Setting up phone access used to
  give no feedback — you showed the QR code, scanned it, and then guessed. Now a
  green "Paired successfully" light appears the moment your phone first connects.
  It confirms a phone has paired since you turned phone access on (not that one
  is connected this second), and resets when you turn phone access off. Phone
  access is unchanged otherwise: off by default, tailnet-only, code on every
  request.

## v0.10.0

- **The Companion stays responsive.** It no longer locks the window while it
  thinks (worst on the first message, when the model loads), and the model
  pre-loads when you open the Companion so the first reply comes back at normal
  speed. Same fix for Import from text.
- **It's honest about your hardware.** The app checks whether your machine can
  run the model you picked and says so plainly — before a multi-gigabyte
  download, and again using real reply speed once you've chatted.
- **Import from text actually works now.** It reads any format, pulls out every
  dose, and uses each substance's standard name so the interaction checker
  recognises it. The screen shows everything it found for review.
- **A first-run choice for the Companion**, asked once on a fresh install.
- **Send feedback in one click** — a Settings card opens a prefilled GitHub
  issue in your browser. Nothing is sent from the app itself.
