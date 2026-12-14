// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// A richer fictional journal for showing the app to someone: about a year of
// entries, so every Stats and Trends view has something to say. Runs seed.mjs
// first (the README entries and the live trip report), then adds the year.
// Deterministic (a seeded random), with every time relative to now. Every
// person and place in it is made up. See README.md in this folder.
// usage: node seed-demo.mjs <portalPort> <token>
//
// What it's shaped to show, comparing the last 90 (or 30) days with the ones before:
// - psilocybin more often, at higher amounts, with more boosters (working up);
// - cannabis and alcohol less often, and fewer combinations of the two;
// - ketamine new in the last few months, closer together, redosed more;
// - MDMA on a steady rhythm of about seven weeks; LSD now and then, with a
//   microdosing stint; a little 2C-B and DMT;
// - caffeine as a routine: more per day lately, and the day's last cup later,
//   some within its half-life of an 11pm bedtime, with sleep rated each morning;
// - lorazepam as needed; a few sitter sessions; plain notes; ratings; moments.
const [port, token] = process.argv.slice(2);
if (!port || !token) throw new Error("usage: node seed-demo.mjs <portalPort> <token>");

await import("./seed.mjs");

const call = async (cmd, args) => {
  const r = await fetch(`http://127.0.0.1:${port}/api/${cmd}`, {
    method: "POST",
    headers: { "Content-Type": "application/json", Authorization: `Bearer ${token}` },
    body: JSON.stringify(args),
  });
  const t = await r.text();
  if (!r.ok) throw new Error(`${cmd} ${r.status}: ${t}`);
  return t ? JSON.parse(t) : null;
};

// mulberry32: the same journal every run (relative to now).
let seed = 0x5eed2026;
const rand = () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = seed;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const chance = (p) => rand() < p;
const between = (a, b) => a + rand() * (b - a);
const pick = (xs) => xs[Math.floor(rand() * xs.length)];
const round = (v, step) => Math.round(v / step) * step;

const now = Date.now();
/** Local time `d` days ago at `hour` (fractional hours fine), as ISO. */
const at = (d, hour) => {
  const t = new Date(now);
  t.setDate(t.getDate() - d);
  t.setHours(0, 0, 0, 0);
  return new Date(t.getTime() + hour * 3_600_000).toISOString();
};
const plus = (iso, h) => new Date(Date.parse(iso) + h * 3_600_000).toISOString();
const localDay = (d) => {
  const t = new Date(now);
  t.setDate(t.getDate() - d);
  return `${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, "0")}-${String(t.getDate()).padStart(2, "0")}`;
};
/** Nothing generated lands on top of the live trip report. */
const SAFE = now - 3 * 3_600_000;

let made = 0;
async function entry({ kind = "session", title = "", start, end, intention = "", setting = "", notes = "", rating = null, sitting = false, doses = [], moments = [] }) {
  if (Date.parse(start) > SAFE) return null;
  const e = await call("create_experience", { input: { kind, title, intention, setting, started_at: start, sitting } });
  for (const d of doses) await call("log_dose", { input: { experience_id: e.id, route: "oral", ...d } });
  for (const m of moments) await call("add_timeline_event", { input: { experience_id: e.id, ...m } });
  await call("update_experience", {
    id: e.id,
    update: { title, intention, setting, notes, rating, started_at: start, ended_at: kind === "note" ? null : (end ?? start), sitting },
  });
  made++;
  return e.id;
}

// ---- people and places (all made up) ----
const FRIENDS = ["Jules", "Noor", "Teo", "Mara", "Robin", "Ines", "Kit"];
const PLACES = ["Fernhollow cabin", "the Juniper Room", "Lake Wenlow", "Marrow Hill", "the allotment", "Kit's attic studio", "Saltmeadow beach", "home"];

const MOODS = [
  ["uneasy", "Coming up, stomach a bit tight", 3],
  ["curious", "Patterns in the wood grain", 4],
  ["giggly", "Everything is funny", 5],
  ["awed", "The trees are breathing slowly", 7],
  ["tender", "Thinking about Grandma Ada", 6],
  ["heavy", "Old sadness, letting it sit", 7],
  ["open", "Long exhale. Room feels bigger", 6],
  ["calm", "Coming down, warm and tired", 3],
  ["joyful", "Dancing badly in the kitchen", 6],
  ["clear", "Wrote three lines I want to keep", 4],
];
const momentsFor = (start, peak) => {
  const n = 2 + Math.floor(rand() * 3);
  const out = [];
  for (let i = 0; i < n; i++) {
    const [mood, note, base] = pick(MOODS);
    out.push({ at: plus(start, 0.6 + i * between(0.8, 1.4)), mood, note, intensity: Math.max(1, Math.min(10, Math.round(base * peak + between(-1, 1)))) });
  }
  return out.sort((a, b) => a.at.localeCompare(b.at));
};

// ---- the year, day by day ----
const generated = [];
for (let d = 364; d >= 1; d--) {
  const old = d / 364; // 1 a year ago, 0 now
  const plan = { d, subs: new Set() };

  if (chance(0.03 + 0.11 * (1 - old))) plan.subs.add("psilocybin");
  if (chance(0.02 + 0.35 * old ** 1.5)) plan.subs.add("cannabis");
  if (chance(0.03 + 0.17 * old)) plan.subs.add("alcohol");
  // Weed and drinks together, mostly in the first half of the year.
  if (plan.subs.has("cannabis") && chance(0.7 * old)) plan.subs.add("alcohol");
  if (d < 200 && chance(0.03 + 0.1 * (1 - d / 200))) plan.subs.add("ketamine");
  if (plan.subs.size) generated.push(plan);
}
// A steady rhythm of MDMA (dev_portal adds a festival night at 40 days).
for (const d of [342, 293, 244, 192, 141, 90]) generated.push({ d, subs: new Set(["mdma"]) });
for (const d of [331, 297, 252, 214, 176, 118, 71, 33, 16]) generated.push({ d, subs: new Set(["lsd"]) });
for (let d = 250; d >= 226; d -= 3) generated.push({ d, subs: new Set(["microdose"]) });
for (const d of [205, 63, 21]) generated.push({ d, subs: new Set(["2cb"]) });
generated.push({ d: 77, subs: new Set(["dmt"]) });
generated.sort((a, b) => b.d - a.d);

const TITLES = {
  psilocybin: ["Mushrooms at Fernhollow", "Quiet mushroom day", "Walk on Marrow Hill", "Mushrooms and music", "Lake Wenlow, mushrooms", "Rainy day journey", "Garden afternoon", "Long sit with Jules"],
  cannabis: ["Evening smoke", "Film night", "Couch and records", "Sunday afternoon", ""],
  alcohol: ["Drinks with Noor", "Teo's birthday", "Pub quiz", "Dinner party", "After-work drinks", ""],
  ketamine: ["Ketamine, eyes closed", "K hole-adjacent", "Ketamine and ambient", "Short ketamine sit"],
  mdma: ["Dancing at the Juniper Room", "MDMA with Mara", "Warehouse night", "Heart-to-heart with Teo", "Saltmeadow beach night", "Roll at the allotment shed"],
  lsd: ["Acid at Saltmeadow", "LSD and the long walk", "Acid day with Ines", "Kit's studio, LSD", "Autumn acid", "LSD, mostly outdoors"],
  microdose: ["Microdose, work day"],
  "2cb": ["2C-B with Noor", "2C-B gallery afternoon"],
  dmt: ["DMT, once"],
};
const INTENTIONS = ["Rest. Nothing to fix.", "Look at the job question honestly.", "Be outside. Notice things.", "Grief, and letting it move.", "Play.", "Reconnect with Jules after the fight.", "Curiosity, no agenda.", "Listen to the body."];
const NOTES = [
  "Took it slow. Wrote a page afterwards.",
  "Harder than expected for an hour, then soft and clear.",
  "Mostly music and blankets. Good.",
  "Felt very close to everyone. Slept well after.",
  "A bit scattered; next time less, and earlier in the day.",
  "Lovely. Want to remember how kind the evening felt.",
  "Too much on my mind going in. Still glad I did it.",
];

// Which strain a mushroom day was, for Stats' strains: Golden Teacher early on,
// then B+ and Penis Envy, a little Natalensis (written two ways, which Stats
// counts as one), and some not said. From the day alone, not rand(), so adding
// strains left the rest of the year as it was.
function strainFor(d) {
  if (d % 7 === 3) return "";
  if (d > 240) return "Golden Teacher";
  if (d % 11 === 5) return d % 2 ? "Natalensis" : "NSS";
  if (d > 120) return "B+";
  return d % 3 ? "Penis Envy" : "B+";
}

function plan(g) {
  const { d, subs } = g;
  const doses = [];
  let start, hours = 2, title = "", rating = null, intention = "", setting = "", notes = "", moments = [];
  const big = subs.has("psilocybin") || subs.has("mdma") || subs.has("lsd") || subs.has("2cb") || subs.has("dmt") || subs.has("ketamine");
  if (subs.has("psilocybin")) {
    start = at(d, between(11, 15));
    const g0 = round(1.0 + 2.0 * (1 - d / 364) ** 2 + between(-0.2, 0.2), 0.1);
    const strain = strainFor(d);
    doses.push({ substance_name: "Psilocybin mushrooms", amount: Math.max(0.5, g0), unit: "g", taken_at: start, strain });
    if (chance(0.08 + 0.45 * (1 - d / 364))) doses.push({ substance_name: "Psilocybin mushrooms", amount: 0.5, unit: "g", taken_at: plus(start, between(1, 1.6)), strain });
    hours = 6;
    title = pick(TITLES.psilocybin);
  }
  if (subs.has("mdma")) {
    start = at(d, between(20.5, 22));
    doses.push({ substance_name: "MDMA", amount: round(between(100, 125), 5), unit: "mg", taken_at: start });
    if (chance(0.7)) doses.push({ substance_name: "MDMA", amount: round(between(40, 60), 5), unit: "mg", taken_at: plus(start, between(1.5, 2.2)) });
    hours = 6;
    title = pick(TITLES.mdma);
  }
  if (subs.has("lsd")) {
    start = at(d, between(10, 13));
    doses.push({ substance_name: "LSD", amount: round(between(75, 150), 5), unit: "µg", taken_at: start });
    hours = 10;
    title = pick(TITLES.lsd);
  }
  if (subs.has("microdose")) {
    start = at(d, between(7.5, 8.5));
    doses.push({ substance_name: "LSD", amount: 10, unit: "µg", taken_at: start });
    hours = 8;
    title = TITLES.microdose[0];
    notes = pick(["Bit more focus, maybe.", "Couldn't tell. Fine day.", "Chatty in the stand-up.", "Slightly wired by 3pm."]);
    rating = 5 + Math.floor(rand() * 2);
  }
  if (subs.has("2cb")) {
    start = at(d, between(15, 19));
    doses.push({ substance_name: "2C-B", amount: round(between(14, 20), 1), unit: "mg", taken_at: start });
    hours = 5;
    title = pick(TITLES["2cb"]);
  }
  if (subs.has("dmt")) {
    start = at(d, 20);
    doses.push({ substance_name: "DMT", amount: 35, unit: "mg", route: "vaporized", taken_at: start });
    hours = 1;
    title = TITLES.dmt[0];
    intention = "Meet it with respect.";
    setting = "Kit's attic studio, Kit sitting.";
    notes = "Twelve minutes that felt like a week. Geometry, then a very kind presence. Shaking hands after, laughing.";
    rating = 9;
  }
  if (subs.has("ketamine")) {
    const s = start ? plus(start, hours - 1) : at(d, between(20, 22));
    start ??= s;
    const recent = Math.max(0, 1 - d / 200);
    doses.push({ substance_name: "Ketamine", amount: round(between(30, 50) + 25 * recent, 5), unit: "mg", route: "insufflated", taken_at: s });
    if (chance(0.15 + 0.6 * recent)) doses.push({ substance_name: "Ketamine", amount: round(between(20, 35), 5), unit: "mg", route: "insufflated", taken_at: plus(s, 0.75) });
    if (chance(0.3 * recent)) doses.push({ substance_name: "Ketamine", amount: 25, unit: "mg", route: "insufflated", taken_at: plus(s, 1.5) });
    hours = Math.max(hours, 2);
    title ||= pick(TITLES.ketamine);
  }
  if (subs.has("alcohol")) {
    const s = start ? plus(start, Math.max(1, hours - 2)) : at(d, between(18.5, 20.5));
    start ??= s;
    const n = 1 + Math.floor(rand() * 3);
    for (let i = 0; i < n; i++) doses.push({ substance_name: "Alcohol", amount: 1 + Math.floor(rand() * 2), unit: "drinks", taken_at: plus(s, i * 1.1) });
    hours = Math.max(hours, n * 1.2);
    title ||= pick(TITLES.alcohol);
  }
  if (subs.has("cannabis")) {
    const s = start ? plus(start, Math.max(1, hours - 1.5)) : at(d, between(19.5, 22.5));
    start ??= s;
    doses.push({ substance_name: "Cannabis", amount: round(between(0.15, 0.4), 0.05), unit: "g", route: pick(["smoked", "vaporized", "vaporized"]), taken_at: s });
    if (!big && chance(0.25)) doses.push({ substance_name: "Cannabis", amount: 0.1, unit: "g", route: "vaporized", taken_at: plus(s, 1.5) });
    hours = Math.max(hours, 2);
    title ||= pick(TITLES.cannabis);
  }
  if (big && !subs.has("dmt") && !subs.has("microdose")) {
    rating = Math.max(3, Math.min(10, Math.round(between(5.5, 9.4))));
    if (chance(0.7)) intention = pick(INTENTIONS);
    if (chance(0.7)) setting = `${pick(PLACES)}${chance(0.6) ? `, with ${pick(FRIENDS)}` : ""}.`;
    if (chance(0.7)) notes = pick(NOTES);
    if (chance(0.5)) moments = momentsFor(start, subs.has("psilocybin") || subs.has("lsd") ? 1.1 : 0.9);
  } else if (!big && chance(0.3)) {
    rating = 4 + Math.floor(rand() * 4);
  }
  return { title, start, end: plus(start, hours), rating, intention, setting, notes, doses, moments };
}

for (const g of generated) await entry(plan(g));

// ---- sitting for someone else: kept, but not counted as my use ----
for (const [d, who, name, amount, unit] of [
  [268, "Jules", "Psilocybin mushrooms", 3, "g"],
  [158, "Teo", "LSD", 120, "µg"],
  [96, "Mara", "Psilocybin mushrooms", 2.2, "g"],
  [24, "Ines", "MDMA", 110, "mg"],
]) {
  const s = at(d, 13);
  await entry({
    title: `Sitting for ${who}`,
    start: s,
    end: plus(s, 6),
    sitting: true,
    intention: `Keep ${who} safe and unhurried.`,
    setting: `${pick(PLACES)}.`,
    notes: `${who} had a big one. Mostly I made tea and held space. Wrote down what they asked me to remember.`,
    doses: [{ substance_name: name, amount, unit, taken_at: s }],
    moments: [{ at: plus(s, 1.5), mood: "steady", note: `${who} crying, then laughing`, intensity: null }],
  });
}

// ---- lorazepam, as needed ----
for (let d = 350; d >= 2; d -= Math.round(between(12, 26))) {
  const s = at(d, between(21, 23.5));
  await entry({ start: s, doses: [{ substance_name: "Lorazepam", amount: pick([0.5, 0.5, 1]), unit: "mg", taken_at: s }] });
}

// ---- caffeine, the routine: more lately, and later in the day ----
const lastCup = new Map();
for (let d = 364; d >= 0; d--) {
  if (chance(0.06)) continue;
  const shift = d < 110 ? 1 - d / 110 : 0; // 0 before, 1 now
  const cups = [between(7, 8.6)];
  if (chance(0.4 + 0.45 * shift)) cups.push(between(11, 13.5));
  if (chance(0.06 + 0.75 * shift)) cups.push(between(15, 17.8));
  if (chance(0.03 + 0.32 * shift)) cups.push(between(18.5, 21));
  const doses = cups.map((h) => ({ substance_name: "Caffeine", amount: round(between(70, 120) + 25 * shift, 5), unit: "mg", taken_at: at(d, h) }));
  const ok = doses.filter((x) => Date.parse(x.taken_at) <= SAFE);
  if (!ok.length) continue;
  await entry({ start: ok[0].taken_at, end: ok.at(-1).taken_at, doses: ok });
  lastCup.set(d, cups.at(-1));
}
await call("set_substance_kind", { substance: "Caffeine", kind: "routine" });
await call("set_substance_kind", { substance: "Lorazepam", kind: "as_needed" });

// ---- bedtime and sleep: worse nights after a late cup ----
await call("set_bedtime", { value: "23:00" });
await call("set_sleep_checkin", { on: true });
for (let d = 80; d >= 1; d--) {
  if (chance(0.15)) continue;
  const late = (lastCup.get(d) ?? 0) >= 18;
  const r = late ? pick([2, 2, 3, 3, 4]) : pick([3, 4, 4, 4, 5, 5]);
  await call("log_sleep", { night: localDay(d), rating: r });
}

// ---- plain notes ----
for (const [d, title, notes] of [
  [330, "Starting this journal", "Mara suggested writing things down. Trying it for a year."],
  [262, "Integration: Fernhollow", "The bit about forgiving myself for the move keeps coming back. Called Mum."],
  [221, "Cutting back on weekday smoking", "Not quitting. Just not on work nights."],
  [181, "Tolerance note", "Mushrooms two weekends running did less the second time. Space them out."],
  [222, "Microdosing: verdict", "Can't honestly tell it apart from a good night's sleep. Stopping."],
  [104, "What Jules said", "That I get quieter when I'm scared, not louder."],
  [67, "Drinking less", "Haven't missed it much. Mornings are better."],
  [45, "Coffee creep", "Four cups yesterday and slept terribly. Watch the afternoon ones."],
  [18, "Plan for the Lake Wenlow weekend", "Lower dose, earlier start, Robin sitting, no phones."],
  [5, "Small thing", "Saw a heron on the way to work and thought of the walk at Marrow Hill."],
]) {
  await entry({ kind: "note", title, start: at(d, 21.5), notes });
}

// ---- plans: one coming up, and one already past, set beside its trip report ----
// The past one is for the latest mushroom trip report at least a few days old.
const mine = (await call("list_experiences", {})).filter(
  (e) => e.kind === "session" && !e.sitting && e.substances.includes("Psilocybin mushrooms") && Date.parse(e.started_at) < now - 3 * 86_400_000,
);
const past = mine.sort((a, b) => Date.parse(b.started_at) - Date.parse(a.started_at))[0];
if (past) {
  const p = await call("save_plan", {
    plan: {
      title: past.title,
      // To the minute, as the Plan screen's time field would have saved it.
      starts_at: new Date(Math.floor(Date.parse(past.started_at) / 60_000) * 60_000).toISOString(),
      intention: "Rest. Let whatever comes up have some room.",
      setting: "Home, phone in the drawer, the good blanket.",
      company: "solo",
      limits: "One booster at most, and only before T+1:30.",
      doses: [
        { substance_name: "Psilocybin mushrooms", amount: 2.5, unit: "g", route: "oral", offset_min: 0, note: "B+" },
        { substance_name: "Psilocybin mushrooms", amount: 0.5, unit: "g", route: "oral", offset_min: 75, note: "Only if it's gentle" },
      ],
      prep: { done: ["tested", "people", "water", "rest"], own: [{ text: "Clear the next morning", done: true }] },
    },
  });
  await call("link_plan", { id: p.id, outcome: { kind: "was", experience_id: past.id } });
}
{
  const t = new Date(now);
  t.setDate(t.getDate() + 4);
  t.setHours(11, 0, 0, 0);
  await call("save_plan", {
    plan: {
      title: "Lake Wenlow weekend",
      starts_at: t.toISOString(),
      intention: "Be outside. Notice things. Nothing to fix.",
      setting: "Lake Wenlow, the north shore path, then the cabin.",
      company: "sitter",
      limits: "No redose after T+2:00. No cannabis until the peak has passed.",
      doses: [
        { substance_name: "Psilocybin mushrooms", amount: 1.5, unit: "g", route: "oral", offset_min: 0, note: "Penis Envy, ground and mixed" },
        { substance_name: "Psilocybin mushrooms", amount: 0.5, unit: "g", route: "oral", offset_min: 90, note: "" },
        { substance_name: "Cannabis", amount: 0.1, unit: "g", route: "vaporized", offset_min: 300, note: "Maybe, on the way down" },
      ],
      prep: { done: ["tested", "people", "home"], own: [{ text: "Robin has the cabin key", done: false }] },
    },
  });
}

console.log(`seeded demo: ${made} more entries`);
