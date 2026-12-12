// Matchup cheat sheet for one of my decks: cheatsheet.html?id=<deck id>.
// Content comes from data/cheatsheets/<deck id>.md (format in markdown.js, parseCheatsheet);
// win rates come from the meta file's Limitless matrix for the deck's archetypeRef.
import { loadJSON, h, markNav, showError, matrixLookup, winRate, verdict, fmtDate } from './common.js';
import { parseCheatsheet, renderMarkdown, inline, slug } from './markdown.js';

markNav();

const root = document.getElementById('cheatsheet');

// null when the file doesn't exist (the deck has no cheat sheet yet).
async function loadText(path) {
  const r = await fetch(path, { cache: 'no-cache' });
  if (r.status === 404) return null;
  if (!r.ok) throw new Error(`Could not load ${path} (${r.status})`);
  return r.text();
}

async function main() {
  const id = new URLSearchParams(location.search).get('id');
  if (!id) {
    root.replaceChildren(h('p.note', 'No deck picked. ', h('a', { href: 'decks.html' }, 'Go to My decks'), '.'));
    return;
  }
  const [md, D, A, F] = await Promise.all([
    loadText(`data/cheatsheets/${encodeURIComponent(id)}.md`),
    loadJSON(`data/decks/${encodeURIComponent(id)}.json`),
    loadJSON('data/archetypes.json').then((x) => x.archetypes),
    loadJSON('data/formats.json'),
  ]);
  if (md === null) {
    root.replaceChildren(h('p.note', `${D.name} doesn't have a cheat sheet yet. `, h('a', { href: `deck.html?id=${encodeURIComponent(D.id)}` }, 'Back to the deck page'), '.'));
    return;
  }
  const fmt = F.formats.find((f) => f.id === D.format) || F.formats[F.formats.length - 1];
  const META = await loadJSON(fmt.data);
  const sheet = parseCheatsheet(md);
  const title = sheet.meta.title || `${D.name} cheat sheet`;
  document.title = `${title} — Ian Plays TCG`;

  const look = matrixLookup(META, 'limitless');
  const ref = D.archetypeRef;
  const refName = ref && A[ref] ? A[ref].name : D.name;
  const place = new Map();
  META.top.forEach((t, i) => place.set(t.id, { rank: i + 1, share: t.limitless?.share }));
  (META.next || []).forEach((t, i) => place.set(t.id, { rank: META.top.length + i + 1, share: t.limitless?.share }));

  const record = (opp) => {
    const r = ref ? look(ref, opp) : null;
    const n = r ? r.w + r.l + r.t : 0;
    return n ? { wr: winRate(r.w, r.l, r.t), n } : null;
  };

  const capture = [`the top 10 captured ${fmtDate(META.captured)}`];
  if (META.next?.length) capture.push(`ranks 11 to 20 ${fmtDate(META.nextCaptured || META.captured)}`);

  root.replaceChildren(
    h(
      'header.cs-head',
      h('p.cs-crumb', h('a', { href: `deck.html?id=${encodeURIComponent(D.id)}` }, D.name)),
      h('h1', title),
      h(
        'p.cs-sub',
        `Win rates are ${refName} results on Limitless online: ${capture.join(', ')}.`,
        sheet.meta.updated ? ` Notes updated ${fmtDate(sheet.meta.updated, { month: 'short', day: 'numeric', year: 'numeric' })}.` : ''
      ),
      sheet.meta.credit ? h('p.cs-credit', { html: inline(sheet.meta.credit) }) : '',
      h(
        'div.cs-actions',
        h('button.btn.primary', { type: 'button', onclick: () => window.print() }, 'Print'),
        ref && A[ref] ? h('a.btn', { href: `guide.html?id=${encodeURIComponent(ref)}` }, 'Full guide') : '',
        h('a.btn', { href: `deck.html?id=${encodeURIComponent(D.id)}` }, 'Deck page')
      )
    ),
    h(
      'nav.cs-jump',
      { 'aria-label': 'Jump to a deck' },
      sheet.groups.flatMap((g) => g.decks.map((d) => h(`a.cs-chip.tone-${g.tone}`, { href: `#${d.id}` }, d.id === ref ? 'Mirror' : A[d.id]?.short || d.name)))
    ),
    sheet.intro ? h('section.cs-math.prose', { html: renderMarkdown(sheet.intro) }) : '',
    h(
      'div.cs-sheet',
      h('div.cs-cols', { 'aria-hidden': 'true' }, h('span', 'Type of matchup'), h('span', 'Deck'), h('span', 'Notes')),
      sheet.groups.map((g) => group(g, A, place, record, sheet.meta.tech))
    )
  );

  const target = location.hash && document.getElementById(decodeURIComponent(location.hash.slice(1)));
  if (target) target.scrollIntoView();
}

// The tag for a sheet's tech card (front matter "tech"), e.g. "Build Chesnaught".
const BUILD = {
  build: (t) => `Build ${t}`,
  maybe: (t) => `${t}: maybe`,
  skip: (t) => `Skip ${t}`,
};

function group(g, A, place, record, tech) {
  const share = g.decks.reduce((s, d) => s + (place.get(d.id)?.share || 0), 0);
  const count = `${g.decks.length} ${g.decks.length === 1 ? 'deck' : 'decks'}${share ? `, ${share.toFixed(1)}% of the field` : ''}`;
  return h(
    `section.cs-group.tone-${g.tone}`,
    h('div.cs-type', h('h2', g.title), h('p.cs-count', count), g.note ? h('div.cs-note', { html: renderMarkdown(g.note) }) : ''),
    h(
      'div.cs-decks',
      g.decks.map((d) => {
        const p = place.get(d.id);
        const rec = record(d.id);
        const v = verdict(rec?.wr);
        // Only top-20 decks have a written guide; others (e.g. Cynthia's Garchomp) show the name alone.
        const name = A[d.id] && p ? h('a', { href: `guide.html?id=${encodeURIComponent(d.id)}` }, d.name) : d.name;
        return h(
          'article.cs-deck',
          { id: d.id },
          h(
            'div.cs-deck-head',
            h('h3', name),
            h(
              `p.cs-wr.${v.key}`,
              { title: rec ? `${v.label}: ${rec.n} games on Limitless` : 'No Limitless games yet' },
              rec ? `${Math.round(rec.wr * 100)}%` : '—',
              rec && v.mark ? h('span.cs-mark', { 'aria-hidden': 'true' }, v.mark) : '',
              rec ? h('span.visually-hidden', ` win rate, ${v.label}`) : ''
            ),
            h('p.cs-games', rec ? `${rec.n} games` : 'no games yet', p ? `, #${p.rank}` : '', p ? h('span.cs-meta-word', ' in the meta') : ''),
            d.order ? h(`p.cs-order.go-${d.order}`, `Go ${d.order}`) : '',
            tech && BUILD[d.build] ? h(`p.cs-build.${d.build}`, BUILD[d.build](tech)) : ''
          ),
          notes(d.md)
        );
      })
    )
  );
}

// A deck's plan: lines written "- **Plan:** …" become steps, the label in a gutter and the text beside it.
function notes(md) {
  const box = h('div.cs-notes', { html: renderMarkdown(md) });
  for (const li of box.querySelectorAll('li')) {
    const first = li.firstChild;
    if (!first || first.nodeName !== 'STRONG' || !/:\s*$/.test(first.textContent)) continue;
    const label = first.textContent.replace(/:\s*$/, '').trim();
    first.remove();
    const rest = [...li.childNodes];
    if (rest[0]?.nodeType === Node.TEXT_NODE) rest[0].textContent = rest[0].textContent.replace(/^\s+/, '');
    li.className = `cs-step cs-step-${slug(label)}`;
    li.replaceChildren(h('span.cs-label', label), h('span.cs-text', h('span.cs-line', rest)));
    li.parentElement.classList.add('cs-steps');
  }
  return box;
}

main().catch((e) => showError(root, e));
