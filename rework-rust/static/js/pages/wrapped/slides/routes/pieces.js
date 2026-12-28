// What the slides are made of: titles, figures, rankings, cards.
import { compact, emojiHtml, faceHtml, html, isCalm, number, told } from 'kotbo/wrapped-texts';
import { YEAR } from 'kotbo/wrapped-stories';

export const TILTS = [-8, 6, -4, 9];
const CARD_TILTS = [-2.5, 2, -1.5, 1.5];
export const MEDALS = ['🥇', '🥈', '🥉'];
/** The empty days before January 1st: the calendar's weeks start on Monday. */
export const DAYS_BEFORE = (new Date(Date.UTC(YEAR, 0, 1)).getUTCDay() + 6) % 7;
export const LEAST = { members: 30, messages: 5000 };

// ---- What slides are made of ----
export const lead = (words, d = 0) => html`<p class="lead r" data-style="--d:${d}">${words}</p>`;
export const sub = (words, d) => html`<p class="sub r" data-style="--d:${d}">${words}</p>`;
export const kick = (words) => html`<p class="kick r">${words}</p>`;
export const entering = (d, content) => html`<div class="r" data-style="--d:${d}">${content}</div>`;
export const actButton = (action, label, variant = 'primary') => html`<button type="button" class="btn btn-${variant} btn-md" data-act="${action}">${label}</button>`;

/** The giant number or words of a slide. A number counts up. */
export function hero(value, { unit = '', d = 1, mode = '' } = {}) {
  const isNumber = typeof value === 'number';
  const text = isNumber ? compact(value) : value;
  const length = text.length + (unit ? unit.length * 0.3 + 0.5 : 0);
  const shown = isNumber ? html`<span aria-label="${text}"><span aria-hidden="true" data-counts-to="${value}">${isCalm() ? text : 0}</span></span>` : value;
  return html`<div class="hero r ${mode}" data-style="--d:${d};--n:${length}"><span class="nu">${shown}${unit && html`<span class="u">${unit}</span>`}</span></div>`;
}

/** The details at the bottom: the value in bold, what it counts under it. */
export const foot = (items, d) => html`<div class="foot r" data-style="--d:${d}">${items.map(([value, label]) => html`<span><b>${typeof value === 'number' ? number(value) : value}</b>${label}</span>`)}</div>`;

/** Bars that fill up, the greatest value taking the whole track. */
export function fill(rows, d) {
  const top = Math.max(...rows.map((row) => row.value), 0);
  return html`<div class="fill r" data-style="--d:${d}">${rows.map((row, i) => html`<div>
    <div class="fl"><span>${row.color && html`<i class="dot" data-style="--c:${row.color}"></i>`}${emojiHtml(row.label)}</span><b>${row.text ?? number(row.value)}</b></div>
    <div class="tr ${!row.color && i % 2 ? 'alt' : ''}"><i data-style="--w:${top > 0 ? Math.max(0, row.value / top) : 0};--k:${i}${row.color ? `;--c:${row.color}` : ''}"></i></div>
  </div>`)}</div>`;
}

/** `rows`: a `person`, its `value`, and what is told `under` its name. */
export const rank = (rows, d) => html`<ol class="rank">${rows.map(({ person, value, under }, i) => html`<li class="r" data-style="--d:${d + i}">
  <span class="ix">${i + 1}</span>${faceHtml(person)}<span class="nm">${person.displayName ?? '—'}${under && html`<small>${under}</small>`}</span><b>${value}</b>
</li>`)}</ol>`;

export const ring = (part, value, label) => html`<div class="wr-ring" data-style="--p:${Math.max(0, Math.min(1, part))};--len:289">
  <svg viewBox="0 0 110 110" aria-hidden="true"><circle class="bgc" cx="55" cy="55" r="46"/><circle class="fgc" cx="55" cy="55" r="46"/></svg>
  <div><b>${value}</b><span>${label}</span></div>
</div>`;

export const stack = (cards, d = 1) => html`<div class="stack">${cards.map((card, i) => entering(d + i, html`<div class="cd" data-style="--rot:${CARD_TILTS[i % 4]}deg"><b>${card.big}</b><span>${card.title}</span><small>${card.sub}</small></div>`))}</div>`;

/** The members who did the most of something, a card by thing. */
const TROPHIES = { roleChanges: 'wr_s_tr_role_changes', mostRoles: 'wr_s_tr_most_roles' };
export const trophies = (items) => stack(items.map(({ key, person, count: times }) => ({
  big: number(times), title: person.displayName ?? '—', sub: told(TROPHIES[key] ?? `wr_s_tr_${key}`) ?? '',
})));

export const emojis = (list, d) => html`<div class="coll r" data-style="--d:${d}">${list.map((one, i) => html`<span data-style="--rot:${TILTS[i % 4]}deg"><span class="ce" aria-hidden="true">${emojiHtml(one.emoji)}</span><b>${number(one.count)}</b></span>`)}</div>`;

export const markdownRows = (breakdown, names) => names.map((name) => ({ label: told({ bold: 'wr_m_md_bold', code: 'wr_m_md_code', quote: 'wr_m_md_quote', spoiler: 'wr_m_md_spoiler', heading: 'wr_m_md_heading' }[name]), value: breakdown[name] }));
