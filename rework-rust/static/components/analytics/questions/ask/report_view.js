// Draws the report of a question in its window.
import { alertOf } from './report_alert.js';
import { chartOf } from './report_chart.js';
import { analysisOf } from './written_analysis.js';
import { el } from './elements.js';

// The views whose figures don't follow the period: nothing to pick.
const FIXED = ['weekly', 'pulse', 'ghosts', 'server-tags', 'alerts', 'reports'];
const PERIODS = [['1', 'an_period_24h'], ['7', 'an_period_7d'], ['30', 'an_period_30d'], ['90', 'an_period_90d'], ['365', 'an_period_365d']];

/**
 * `show(report)` reads another period, `ask` opens another question. Returns `draw`, which
 * shows `desk.shown`.
 */
export function reportView({ dialog, body, desk, asked, t, fileOf, isCompared, show, ask, showSharing }) {
  const { views } = asked;
  const lang = document.documentElement.lang || undefined;

  function periodPicker(report) {
    const periods = PERIODS.filter(([value]) => !asked.limit || Number(value) <= asked.limit);
    if (FIXED.includes(report.view.id) || report.range || periods.length < 2) return null;
    const picker = el('fieldset', 'segmented', el('legend', 'segmented__legend', t('anx_ask_period')), ...periods.map(([value, key]) => {
      const radio = Object.assign(el('input', 'segmented__input'), { type: 'radio', name: 'ask-period', value, checked: value === report.period });
      radio.addEventListener('change', () => show({ ...report, period: value, found: undefined, failed: undefined, analysis: undefined }));
      return el('label', 'segmented__option', radio, el('span', '', t(key)));
    }));
    return el('div', 'ask-report__period', picker);
  }

  const when = (stamp) => new Date(stamp).toLocaleDateString(lang, { day: 'numeric', month: 'long', year: 'numeric' });

  function lineOf(item) {
    const content = [el('span', '', el('span', '', item.label), item.sub ? el('span', '', item.sub) : null), el('b', '', item.value)];
    // A member leads to their file, a channel to its sheet.
    const { kind, id } = item.open ?? {};
    const file = kind === 'member' ? fileOf(id) : kind === 'channel' ? `${asked.channelSheets}${encodeURIComponent(id)}` : null;
    return el('li', '', file ? Object.assign(el('a', 'ask-report__line', ...content), { href: file }) : el('div', 'ask-report__line', ...content));
  }

  function draw() {
    const { question, view, parsed, recognized, channel, member, range, found, failed } = desk.shown;
    dialog.querySelector('#ask-report-title').textContent = question;
    dialog.querySelector('[data-ask-about]').textContent = view.section === view.title ? view.title : `${view.section} · ${view.title}`;
    dialog.querySelector('[data-ask-goes]').textContent = t('anx_ask_go', { view: view.title });
    dialog.querySelector('[data-ask-pins] span').textContent = t(desk.pinned.includes(question) ? 'anx_ask_unpin' : 'anx_ask_pin');
    dialog.querySelector('[data-ask-copies]').disabled = !found;
    showSharing();
    body.setAttribute('aria-busy', String(!found && !failed));
    const scopes = [channel && t('anx_ask_scope_channel', { name: channel.name }), member && t('anx_ask_scope_member', { name: member.name }), parsed.range && range && t('anx_ask_range', { from: when(range.start), to: when(range.end) })].filter(Boolean);
    const parts = [
      !recognized && el('p', 'ask-report__note', t('anx_ask_none', { query: question })),
      scopes.length && el('div', 'ask-report__scopes', ...scopes.map((scope) => el('span', 'ask-report__scope', scope))),
      alertOf(desk.shown, { asked, t, leaves: () => { desk.isLeaving = true; } }),
      periodPicker(desk.shown),
    ];
    if (failed) parts.push(el('p', 'ask-report__failed', failed));
    else if (!found) parts.push(el('div', 'ask-report__loading', el('i'), el('i'), el('i')));
    else {
      const next = (found.next ?? []).flatMap((id) => views.find((each) => each.id === id) ?? []);
      parts.push(
        found.note && el('p', 'ask-report__note', found.note),
        found.headline && el('div', '', el('p', 'ask-report__label', found.headline.label), el('p', 'ask-report__figure', found.headline.value), found.headline.sub ? el('p', 'ask-report__label', found.headline.sub) : null),
        analysisOf(desk.shown.analysis, t),
        found.insights?.length && el('ul', 'ask-report__insights', ...found.insights.map((line) => el('li', '', line))),
        found.chart && chartOf(found.chart, isCompared(desk.shown), t),
        found.facts.length && el('dl', 'ask-report__facts', ...found.facts.map((fact) => el('div', 'ask-report__fact', el('dt', '', fact.label), el('dd', '', fact.value), fact.sub ? el('dd', '', fact.sub) : null))),
        ...found.lists.filter((section) => section.items.length).map((section) => el('section', '', el('h3', 'ask-report__title', section.title), el('ul', 'ask-report__list', ...section.items.map(lineOf)))),
        next.length && el('section', '', el('h3', 'ask-report__title', t('anx_ask_next')), el('div', 'ask-report__next', ...next.map((target) => {
          const button = Object.assign(el('button', 'btn btn-secondary btn-sm', target.title), { type: 'button' });
          // The report of a view that carries the question on.
          button.addEventListener('click', () => ask(target.title, target.id, false));
          return button;
        }))),
      );
    }
    body.replaceChildren(...parts.filter(Boolean));
  }

  return draw;
}
