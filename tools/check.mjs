// Sanity checks for the data files. Usage: node tools/check.mjs
import { readFileSync, readdirSync, existsSync } from 'node:fs';
import { parseList, countCards } from '../assets/js/decklist.js';
import { tierFor } from '../assets/js/cp.js';
import { splitChapters, parseCheatsheet, cheatsheetSteps, CHEATSHEET_TONES, CHEATSHEET_STEPS, CHEATSHEET_ORDERS, CHEATSHEET_BUILDS } from '../assets/js/markdown.js';
import { formatState } from '../assets/js/common.js';

const root = new URL('..', import.meta.url);
const read = (p) => JSON.parse(readFileSync(new URL(p, root)));
const problems = [];
const F = read('data/formats.json');
const A = read('data/archetypes.json').archetypes;

for (const f of F.formats) {
  const m = read(f.data);
  for (const t of [...m.top, ...(m.next || [])]) if (!A[t.id]) problems.push(`${f.data}: unknown archetype "${t.id}"`);
  for (const [src, recs] of Object.entries(m.matrix || {}))
    for (const r of recs) for (const id of [r[0], r[1]]) if (!A[id]) problems.push(`${f.data} ${src}: unknown archetype "${id}"`);
  // Major events: newest first; each placing is a known archetype or one named in the event's "labels".
  let prev = '9999';
  for (const [i, ev] of (m.events || []).entries()) {
    const where = `${f.data} events[${i}] (${ev.name})`;
    if (!/^\d{4}-\d{2}-\d{2}$/.test(ev.date || '')) problems.push(`${where}: date should be YYYY-MM-DD`);
    else if (ev.date > prev) problems.push(`${where}: events should be newest first`);
    prev = ev.date || prev;
    let last = 0;
    for (const [place, player, , id] of ev.top || []) {
      if (!Number.isInteger(place) || place <= last) problems.push(`${where}: placings should be whole numbers in order (${player})`);
      last = place;
      if (!A[id] && !ev.labels?.[id]) problems.push(`${where}: "${id}" (${player}) isn't an archetype or in "labels"`);
    }
  }
}
for (const [id, a] of Object.entries(A)) {
  const mdl = a.model;
  if (!mdl?.attackers?.length) problems.push(`archetype ${id}: no attackers`);
  if (!mdl?.speed?.first || !mdl?.speed?.second) problems.push(`archetype ${id}: no speed curve`);
}
const CP = read('data/championship.json');
for (const t of CP.tiers) if (!CP.groups.some((g) => g.id === t.group)) problems.push(`data/championship.json: tier ${t.id} has unknown group ${t.group}`);
for (const [i, r] of (CP.extra || []).entries()) if (!tierFor(r.event, CP)) problems.push(`data/championship.json: extra[${i}] event "${r.event}" isn't a CP event`);
const index = read('data/decks/index.json');
const TECH_LOG = ['played', 'missed', 'skipped'];
const files = readdirSync(new URL('data/decks/', root)).filter((f) => f.endsWith('.json') && f !== 'index.json');
for (const f of files) {
  const d = read(`data/decks/${f}`);
  const where = `data/decks/${f}`;
  if (`${d.id}.json` !== f) problems.push(`${where}: id "${d.id}" doesn't match the file name`);
  if (!d.example && !index.includes(d.id)) problems.push(`${where}: not listed in data/decks/index.json`);
  const n = countCards(parseList(d.list));
  if (n.total !== 60) problems.push(`${where}: ${n.total} cards`);
  if (!F.formats.some((x) => x.id === d.format)) problems.push(`${where}: unknown format "${d.format}"`);
  if (d.archetypeRef && !A[d.archetypeRef]) problems.push(`${where}: unknown archetypeRef "${d.archetypeRef}"`);
  if (d.compare && (d.compare === d.id || !files.includes(`${d.compare}.json`))) problems.push(`${where}: "compare" should name another deck file`);
  if (JSON.stringify(d).includes('TODO')) problems.push(`${where}: still has TODOs`);
  for (const k of Object.keys(d.matchups || {})) if (!A[k]) problems.push(`${where}: matchup for unknown archetype "${k}"`);
  for (const [i, r] of (d.results || []).entries()) {
    if (!Number.isInteger(r.place) || r.place < 1) problems.push(`${where}: results[${i}] needs a whole-number place`);
    if (r.date && !/^\d{4}-\d{2}-\d{2}$/.test(r.date)) problems.push(`${where}: results[${i}] date should be YYYY-MM-DD`);
    if (!tierFor(r.event, CP)) problems.push(`${where}: results[${i}] event "${r.event}" isn't a CP event in data/championship.json (use League Challenge, League Cup, Regional, Special or International)`);
  }
  // Logged games: a meta deck id, or opp null with oppName for a deck outside the meta.
  for (const [i, r] of (d.record || []).entries()) {
    if (r.opp ? !A[r.opp] : !r.oppName) problems.push(`${where}: record[${i}] needs a known archetype id in "opp", or "opp": null with "oppName"`);
    const n = ['w', 'l', 't'].map((k) => r[k] ?? 0);
    if (!n.every((x) => Number.isInteger(x) && x >= 0) || !n.some((x) => x > 0)) problems.push(`${where}: record[${i}] needs whole-number w, l, t with at least one game`);
    if (r.date && !/^\d{4}-\d{2}-\d{2}$/.test(r.date)) problems.push(`${where}: record[${i}] date should be YYYY-MM-DD`);
    if (r.tech != null && !TECH_LOG.includes(r.tech)) problems.push(`${where}: record[${i}] tech should be one of ${TECH_LOG.join(', ')}`);
    if (r.tech != null && !d.tech) problems.push(`${where}: record[${i}] logs a tech card but the deck has no "tech"`);
  }
}
for (const id of index) if (!files.includes(`${id}.json`)) problems.push(`data/decks/index.json lists "${id}" but the file is missing`);

// Deck guides: every top-20 deck of the live format (top plus next) needs one, with a 60-card list and playthroughs.
const REQUIRED = ['At a glance', 'The list', 'Card by card', 'Playthroughs', 'Matchup cheat sheet'];
const guides = readdirSync(new URL('data/guides/', root)).filter((f) => f.endsWith('.md'));
const live = formatState(F.formats).live;
{
  const lm = read(live.data);
  for (const t of [...lm.top, ...(lm.next || [])]) if (!guides.includes(`${t.id}.md`)) problems.push(`data/guides/${t.id}.md: missing (it is a top-20 deck in ${live.id})`);
}
for (const f of guides) {
  const where = `data/guides/${f}`;
  const id = f.replace(/\.md$/, '');
  if (!A[id]) problems.push(`${where}: no archetype "${id}"`);
  const text = readFileSync(new URL(where, root), 'utf8');
  const g = splitChapters(text);
  const titles = g.chapters.map((c) => c.title);
  for (const r of REQUIRED) if (!titles.includes(r)) problems.push(`${where}: no "## ${r}" chapter`);
  if (!g.meta.list || !g.meta.updated) problems.push(`${where}: front matter needs list and updated`);
  const fences = [...text.matchAll(/```(\w+)\n([\s\S]*?)```/g)];
  const lists = fences.filter((m) => m[1] === 'decklist');
  if (lists.length !== 1) problems.push(`${where}: ${lists.length} decklist blocks (want 1)`);
  for (const m of lists) {
    const n = countCards(parseList(m[2]));
    if (n.total !== 60) problems.push(`${where}: decklist has ${n.total} cards`);
  }
  const plays = fences.filter((m) => m[1] === 'play');
  if (plays.length < 3) problems.push(`${where}: ${plays.length} playthroughs (want at least 3)`);
  for (const m of plays) {
    const lines = m[2].split('\n').filter((l) => l.trim());
    if (!lines.some((l) => /^lesson:/i.test(l))) problems.push(`${where}: a playthrough has no lesson`);
    for (const l of lines) if (!/^(setup|lesson|you \d+|opp \d+):\s/i.test(l)) problems.push(`${where}: playthrough line not understood: "${l.slice(0, 50)}"`);
  }
}

// Cheat sheets: data/cheatsheets/<deck id>.md for decks with "cheatsheet": true. Groups need a tone and decks,
// every deck row a known archetype and the five plan steps, and every top-20 deck of the deck's format a row.
const sheetDir = new URL('data/cheatsheets/', root);
const sheets = existsSync(sheetDir) ? readdirSync(sheetDir).filter((f) => f.endsWith('.md')) : [];
for (const f of files) {
  const d = read(`data/decks/${f}`);
  if (d.cheatsheet && !sheets.includes(f.replace(/\.json$/, '.md'))) problems.push(`data/decks/${f}: "cheatsheet" is set but data/cheatsheets/${d.id}.md is missing`);
}
for (const f of sheets) {
  const where = `data/cheatsheets/${f}`;
  const id = f.replace(/\.md$/, '');
  if (!files.includes(`${id}.json`)) {
    problems.push(`${where}: no deck file data/decks/${id}.json`);
    continue;
  }
  const d = read(`data/decks/${id}.json`);
  if (!d.cheatsheet) problems.push(`${where}: set "cheatsheet": true in data/decks/${id}.json so the deck page links here`);
  const s = parseCheatsheet(readFileSync(new URL(where, root), 'utf8'));
  if (!s.meta.updated) problems.push(`${where}: front matter needs updated`);
  if (!s.groups.length) problems.push(`${where}: no "## " groups`);
  const seen = new Set();
  for (const g of s.groups) {
    if (!CHEATSHEET_TONES.includes(g.tone)) problems.push(`${where}: group "${g.title}" needs a tone in braces, one of ${CHEATSHEET_TONES.join(', ')}`);
    if (!g.decks.length) problems.push(`${where}: group "${g.title}" has no "### " decks`);
    for (const k of g.decks) {
      if (!k.id || !A[k.id]) problems.push(`${where}: "${k.name}" needs a known archetype id in braces`);
      else if (seen.has(k.id)) problems.push(`${where}: ${k.id} appears twice`);
      seen.add(k.id);
      if (!CHEATSHEET_ORDERS.includes(k.order)) problems.push(`${where}: "${k.name}" needs the turn order after its id, e.g. {${k.id || 'deck-id'} first} or {${k.id || 'deck-id'} second}`);
      if (s.meta.tech && !CHEATSHEET_BUILDS.includes(k.build))
        problems.push(`${where}: "${k.name}" needs whether to build ${s.meta.tech} after the turn order: one of ${CHEATSHEET_BUILDS.join(', ')}`);
      if (!s.meta.tech && k.build) problems.push(`${where}: "${k.name}" has "${k.build}" but the front matter has no tech card`);
      const steps = cheatsheetSteps(k.md);
      if (steps.join('|') !== CHEATSHEET_STEPS.join('|'))
        problems.push(`${where}: "${k.name}" needs one "- **Step:** text" line for each of ${CHEATSHEET_STEPS.join(', ')}, in that order (found ${steps.join(', ') || 'none'})`);
    }
  }
  const fm = F.formats.find((x) => x.id === d.format);
  if (fm) {
    const m = read(fm.data);
    for (const t of [...m.top, ...(m.next || [])]) if (!seen.has(t.id)) problems.push(`${where}: no row for ${t.id} (a top-20 deck in ${fm.id})`);
  }
}

// Streamed matches: decks must be known archetypes (or null with a label), events must exist, and each match needs a way to watch it.
const S = read('data/streams.json');
for (const [i, m] of S.matches.entries()) {
  const where = `data/streams.json match ${i + 1}`;
  const ev = S.events[m.event];
  if (!ev) problems.push(`${where}: unknown event "${m.event}"`);
  for (const side of [m.p1, m.p2]) {
    if (side.deck && !A[side.deck]) problems.push(`${where}: unknown archetype "${side.deck}"`);
    if (!side.deck && !side.label) problems.push(`${where}: a side with no deck needs a label`);
  }
  if (!Array.isArray(m.score) || m.score.length !== 2) problems.push(`${where}: score should be [p1 games, p2 games]`);
  if (m.video && !/^https:\/\/(www\.)?(youtube\.com|youtu\.be|twitch\.tv)\//.test(m.video)) problems.push(`${where}: video should be a YouTube or Twitch link`);
  if (!m.video && !(ev?.page && Number.isFinite(m.t))) problems.push(`${where}: no video, so it needs t and an event page`);
}
for (const [k, e] of Object.entries(S.events)) if (!F.formats.some((f) => f.id === e.format)) problems.push(`data/streams.json event ${k}: unknown format "${e.format}"`);

if (problems.length) {
  console.log(problems.map((p) => `✗ ${p}`).join('\n'));
  process.exit(1);
}
console.log(`✓ ${Object.keys(A).length} archetypes, ${F.formats.length} formats, ${files.length} deck files, ${guides.length} guides, ${sheets.length} cheat sheet${sheets.length === 1 ? '' : 's'} and ${S.matches.length} streamed matches look fine.`);
