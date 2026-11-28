// Championship Points and Best Finish Limits. Pure functions, so tools/check.mjs can use them too.
// C is data/championship.json; finishes are { place, event, players?, date?, deck?, deckName? }.

const norm = (s) => String(s || '').trim().toLowerCase();

export function tierFor(event, C) {
  const e = norm(event);
  return C.tiers.find((t) => t.aliases.some((a) => norm(a) === e)) || null;
}

// CP for one finish. players unknown → the kicker is assumed met (flagged).
export function cpFor(f, tier) {
  const row = tier.rows.find((r) => f.place <= r.to);
  if (!row) return { cp: 0, why: `${tier.name}s pay down to ${tier.rows[tier.rows.length - 1].to}th` };
  if (f.players != null && f.players < row.kicker) return { cp: 0, why: `needs ${row.kicker}+ players for this place (had ${f.players})` };
  return { cp: row.cp, assumed: f.players == null && row.kicker > 0 ? row.kicker : 0 };
}

export function topCp(tier) {
  return tier.rows[0].cp;
}

// Every finish from the deck files plus the extra list in championship.json.
export function collectFinishes(decks, C) {
  const out = [];
  for (const d of decks) for (const r of d.results || []) out.push({ ...r, deck: d.id, deckName: d.name });
  for (const r of C.extra || []) out.push({ ...r });
  return out;
}

export function tally(finishes, C) {
  const unmatched = [];
  const scored = [];
  for (const f of finishes) {
    const tier = tierFor(f.event, C);
    if (!tier) {
      unmatched.push(f);
      continue;
    }
    scored.push({ ...f, tier, ...cpFor(f, tier) });
  }
  const groups = C.groups.map((g) => {
    const tiers = C.tiers.filter((t) => t.group === g.id);
    const mine = scored
      .filter((s) => s.tier.group === g.id)
      .sort((a, b) => b.cp - a.cp || a.place - b.place || (b.date || '').localeCompare(a.date || ''));
    const counted = mine.filter((s) => s.cp > 0).slice(0, g.bfl);
    const rest = mine.filter((s) => !counted.includes(s));
    const sum = counted.reduce((a, s) => a + s.cp, 0);
    const best = Math.max(...tiers.map(topCp));
    // The most a single typical event of this group adds: a win at its lowest tier (League Challenge, Cup, Regional).
    const win = Math.min(...tiers.map(topCp));
    const lowest = counted.length ? counted[counted.length - 1].cp : 0;
    const next =
      counted.length < g.bfl
        ? { open: g.bfl - counted.length, gain: win }
        : { open: 0, gain: Math.max(0, win - lowest), replaces: lowest };
    return { ...g, tiers, counted, rest, sum, max: g.bfl * best, win, next };
  });
  const total = groups.reduce((a, g) => a + g.sum, 0);
  return { total, groups, unmatched, scored };
}
