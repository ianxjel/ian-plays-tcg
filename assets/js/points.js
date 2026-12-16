import { loadJSON, h, fmtDate, markNav, showError, ordinal } from './common.js';
import { collectFinishes, tally } from './cp.js';

markNav();

const MEDAL = { 1: '🥇', 2: '🥈', 3: '🥉' };

async function main() {
  const box = document.getElementById('points');
  const [C, ids] = await Promise.all([loadJSON('data/championship.json'), loadJSON('data/decks/index.json')]);
  const decks = await Promise.all(ids.map((id) => loadJSON(`data/decks/${id}.json`)));
  const T = tally(collectFinishes(decks, C), C);
  const lc = T.groups.find((g) => g.id === 'league-challenge');
  const L = C.worlds.line;
  const assumed = T.scored.filter((s) => s.assumed && s.cp > 0);

  const parts = [
    h(
      'div.stat-strip',
      h('div', h('div.v', `${T.total} CP`), h('div.k', `${C.seasonName}, ${C.division}`)),
      h('div', h('div.v', `${T.total} / ${L.cp}`), h('div.k', T.total >= L.cp ? `Above the ${ordinal(L.rank)}-place line` : `${L.cp - T.total} CP to ${ordinal(L.rank)} place`)),
      h('div', h('div.v', `${lc.counted.length} / ${lc.bfl}`), h('div.k', 'League Challenge slots used'))
    ),
    h('div.meter', { style: { marginTop: '12px' }, title: `${T.total} of ${L.cp} CP` }, h('span', { style: { width: `${Math.min(100, (T.total / L.cp) * 100)}%` } })),
    h(
      'p.small',
      `Worlds race: the top ${C.worlds.invites} in ${C.zone} get invites. ${ordinal(L.rank)} place had ${L.cp} CP on ${fmtDate(L.date, { month: 'short', day: 'numeric' })} (`,
      h('a', { href: L.source.url }, 'leaderboard'),
      `). ${L.note}`
    ),
    h(
      'section.section',
      h('div.section-head', h('div', h('h2', 'Best Finish Limits'), h('p.small', 'Only your best finishes of each kind count, up to the BFL. A better finish replaces your lowest one once the slots are full.'))),
      h('div.bfl-grid', T.groups.map(groupCard))
    ),
    assumed.length
      ? h(
          'p.note',
          `Player counts aren't logged for ${assumed.length} finish${assumed.length > 1 ? 'es' : ''}, so ${assumed.length > 1 ? 'they count' : 'it counts'} as if the event was big enough (${[...new Set(assumed.map((s) => `${ordinal(s.place)} at a ${s.tier.name} needs ${s.assumed}+ players`))].join('; ')}). Add "players" to the result to check it.`
        )
      : null,
    T.unmatched.length ? h('p.note', `Not counted (event type not recognised): ${T.unmatched.map((f) => `${ordinal(f.place)} at "${f.event}"`).join(', ')}.`) : null,
    finishesSection(T),
    tablesSection(C),
  ];
  box.replaceChildren(...parts.filter(Boolean));
}

function slotBoxes(g) {
  const boxes = [];
  for (let i = 0; i < g.bfl; i++) {
    const s = g.counted[i];
    boxes.push(s ? h(`span.slot.filled.p${Math.min(s.place, 4)}`, { title: `${ordinal(s.place)} at a ${s.tier.name}` }, h('b', s.cp), h('small', ordinal(s.place))) : h('span.slot', h('small', 'open')));
  }
  return h('div.slots', boxes);
}

function groupCard(g) {
  const nxt = g.next.open
    ? `${g.next.open} slot${g.next.open > 1 ? 's' : ''} open: a win adds ${g.win} CP.`
    : g.next.gain
      ? `Full. A win replaces your ${g.next.replaces} and adds ${g.next.gain} CP.`
      : `Full of wins: nothing more to gain at this level.`;
  return h(
    'div.bfl-card',
    h('div.bfl-top', h('h3', g.name), h('span.small', `BFL ${g.bfl}`)),
    h('div.bfl-sum', h('b', `${g.sum} CP`), h('span.small', ` counted`)),
    slotBoxes(g),
    h('p.small', { style: { margin: '10px 0 0' } }, nxt),
    g.rest.length ? h('p.small', { style: { margin: '4px 0 0' } }, `Not counting: ${g.rest.map((s) => `${ordinal(s.place)} (${s.cp} CP${s.why ? `, ${s.why}` : ''})`).join(', ')}.`) : null
  );
}

function finishesSection(T) {
  const rows = [...T.scored].sort((a, b) => (b.date || '').localeCompare(a.date || '') || b.cp - a.cp);
  const counted = new Set(T.groups.flatMap((g) => g.counted));
  return h(
    'section.section',
    h('h2', 'All finishes'),
    rows.length
      ? h(
          'table.odds.finishes',
          h('thead', h('tr', h('th', 'Finish'), h('th', 'Deck'), h('th', 'CP'))),
          h(
            'tbody',
            rows.map((s) =>
              h(
                'tr',
                h('td', MEDAL[s.place] ? `${MEDAL[s.place]} ` : '', h('b', ordinal(s.place)), ` ${s.tier.name}`, s.date ? h('small', ` · ${fmtDate(s.date)}`) : '', s.players ? h('small', ` · ${s.players} players`) : ''),
                h('td', s.deck ? h('a', { href: `deck.html?id=${encodeURIComponent(s.deck)}` }, s.deckName) : s.guide ? h('a', { href: `guide.html?id=${encodeURIComponent(s.guide)}` }, s.deckName) : s.deckName || '—'),
                h('td', counted.has(s) ? h('b', s.cp) : h('span.small', `${s.cp} (not counting)`))
              )
            )
          )
        )
      : h('p', 'No finishes logged yet.'),
    h('p.small', 'Finishes come from each deck\'s "results" list. Finishes with a deck that isn\'t on the site go in "extra" in data/championship.json.')
  );
}

function tablesSection(C) {
  return h(
    'section.section',
    h('h2', 'CP tables'),
    h('p', C.worlds.note),
    C.tiers.map((t) =>
      h(
        'details.sub.mu',
        { style: { padding: '0 16px' } },
        h('summary', `${t.name} (BFL ${C.groups.find((g) => g.id === t.group).bfl}${C.tiers.filter((x) => x.group === t.group).length > 1 ? ', shared' : ''})`),
        h(
          'table.odds',
          h('thead', h('tr', h('th', 'Place'), h('th', 'CP'), h('th', 'Needs players'))),
          h(
            'tbody',
            t.rows.map((r, i) => {
              const from = i ? t.rows[i - 1].to + 1 : 1;
              return h('tr', h('td', from === r.to ? ordinal(r.to) : `${ordinal(from)}–${ordinal(r.to)}`), h('td', r.cp), h('td', r.kicker ? `${r.kicker}+` : 'any'));
            })
          )
        )
      )
    ),
    h('p.small', `Values for the ${C.seasonName} (started ${fmtDate(C.start, { month: 'short', day: 'numeric', year: 'numeric' })}); Pokémon says they can change. Sources: `, C.sources.map((s, i) => [i ? ', ' : '', h('a', { href: s.url }, s.label)]), '.')
  );
}

main().catch((e) => showError(document.getElementById('points'), e));
