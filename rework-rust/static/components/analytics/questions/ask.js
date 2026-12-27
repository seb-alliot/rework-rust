// « Ask your question » (Ctrl J): the search of the statistics, like a command
// palette. Any question opens a small report; closing it leads to the
// statistic it is about, circled for a moment on its page.
//   <dialog id="ask-palette" data-ask='{"api", "views", "period", "texts", …}'>
//   <dialog id="ask-report">
// The report has its own period, set by the sentence or by its picker: the
// page takes it when the report is closed.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { reportToText, reportsOf } from './report.js';
import { curvesOf, startSharing } from './share.js';
import { channelMention, memberMention, normalize, parseStatQuery, searchViews, targetView, titleWords } from './words.js';

const RECENT_KEY = 'kotbo:analytics-ask-recent';
const PINNED_KEY = 'kotbo:analytics-ask-pinned';
const LANDED_KEY = 'kotbo:analytics-landed';
const DRAFT_KEY = 'kotbo:alert-draft';
// The views whose figures don't follow the period: nothing to pick.
const FIXED = ['weekly', 'pulse', 'ghosts', 'server-tags', 'alerts', 'reports'];
const PERIODS = [['1', 'an_period_24h'], ['7', 'an_period_7d'], ['30', 'an_period_30d'], ['90', 'an_period_90d'], ['365', 'an_period_365d']];

function kept(key, most) {
  try {
    const list = JSON.parse(localStorage.getItem(key) ?? '[]');
    return Array.isArray(list) ? list.filter((question) => typeof question === 'string').slice(0, most) : [];
  } catch {
    return [];
  }
}

function keep(key, list) {
  try { localStorage.setItem(key, JSON.stringify(list)); } catch { /* storage refused: the list stays in memory */ }
}

/** `<tag class="…">` holding `children`, texts or elements. */
function el(tag, className, ...children) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  element.append(...children.filter((child) => child !== null && child !== undefined && child !== ''));
  return element;
}

/** `signal`: ends with the page's part these two dialogs are in. */
function start(palette, dialog, signal) {
  const asked = JSON.parse(palette.dataset.ask);
  const { views, texts } = asked;
  const t = (key, values = {}) => (texts[key] ?? key).replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');
  const lang = document.documentElement.lang || undefined;
  const { buildReport } = reportsOf(asked);
  const titles = titleWords(views);
  const examples = ['anx_ask_ex_week', 'anx_ask_ex_daily', 'anx_ask_ex_top', 'anx_ask_ex_left'].map((key) => t(key));
  const input = palette.querySelector('[data-ask-input]');
  const list = palette.querySelector('[data-ask-rows]');
  const body = dialog.querySelector('[data-ask-report]');
  const iconOf = (name) => palette.querySelector(`[data-ask-icon="${name}"]`).content.cloneNode(true);
  const fileOf = (id) => asked.memberFile?.replace(asked.memberMark, encodeURIComponent(id));

  let recent = kept(RECENT_KEY, 5);
  let pinned = kept(PINNED_KEY, 10);
  let rows = [];
  let selected = 0;
  let people = [];
  // The report shown: `{ question, view, parsed, recognized, channel, member }`,
  // with its period and what it found.
  let shown = null;
  let isLeaving = false;

  // ── The palette ──────────────────────────────────────────────────────────
  function rowsOf(text) {
    const row = (id, group, label, about, icon, run) => ({ id, group, label, about, icon, run });
    if (!text) {
      return [
        ...pinned.map((question) => row(`pin-${question}`, t('anx_ask_pinned'), question, t('anx_ask_report'), 'star', () => ask(question))),
        ...recent.filter((question) => !pinned.includes(question)).map((question) => row(`recent-${question}`, t('anx_ask_recent'), question, t('anx_ask_report'), 'clock', () => ask(question))),
        ...examples.filter((example) => !recent.includes(example) && !pinned.includes(example)).map((example) => row(`ex-${example}`, t('anx_ask_examples'), example, t('anx_ask_report'), 'search', () => ask(example))),
      ];
    }
    const target = targetView(text, views);
    const view = views.find((each) => each.id === target);
    const report = row('report', t('anx_ask_report'), text, view ? `${view.section} · ${view.title}` : t('anx_ask_fallback'), 'bar-chart-2', () => ask(text));
    const others = searchViews(text, views).filter((each) => each.id !== target).map((each) => row(`view-${each.id}`, t('anx_ask_views'), each.title, each.section, 'trending-up', () => ask(text, each.id)));
    // What was asked or pinned before completes the sentence being typed.
    const wanted = normalize(text);
    const completions = [...new Set([...pinned, ...recent, ...examples])]
      .filter((question) => question !== text && normalize(question).includes(wanted))
      .slice(0, 3)
      .map((question) => row(`suggest-${question}`, t('anx_ask_suggestions'), question, t('anx_ask_report'), 'search', () => ask(question)));
    // A sentence not recognized: a member found comes before the overview.
    return view ? [report, ...completions, ...others] : [...people, report, ...completions, ...others];
  }

  function select(index) {
    selected = index;
    [...list.querySelectorAll('.ask-row')].forEach((button, at) => button.setAttribute('aria-selected', String(at === selected)));
  }

  function drawRows() {
    rows = rowsOf(input.value.trim());
    selected = Math.min(selected, Math.max(0, rows.length - 1));
    list.replaceChildren(...rows.flatMap((row, index) => {
      const button = el('button', 'ask-row', el('span', 'ask-row__icon', iconOf(row.icon)), el('span', 'ask-row__text', el('span', 'ask-row__label', row.label), el('span', 'ask-row__about', row.about)), el('kbd', 'ask-key', '↵'));
      button.type = 'button';
      button.setAttribute('aria-selected', String(index === selected));
      button.addEventListener('click', row.run);
      button.addEventListener('mouseenter', () => select(index));
      return row.group === rows[index - 1]?.group ? [button] : [el('p', 'ask-palette__group', row.group), button];
    }));
  }

  // A word that points at no view may be the name of a member.
  let searching = 0;
  function searchPeople() {
    const text = input.value.trim();
    clearTimeout(searching);
    people = [];
    // The name is searched as it was typed, uncorrected.
    const name = text.split(/\s+/).at(-1) ?? '';
    if (name.length < 3 || !asked.memberFile || targetView(text, views) !== null) return;
    searching = setTimeout(async () => {
      const members = await membersNamed(name, 4);
      if (input.value.trim() !== text || !palette.open) return;
      people = members.map((member) => ({ id: `member-${member.id}`, group: t('an_tab_members'), label: member.displayName, about: `@${member.username}`, icon: 'user', run: () => location.assign(fileOf(member.id)) }));
      selected = 0;
      drawRows();
    }, 400);
  }

  function open() {
    input.value = '';
    selected = 0;
    people = [];
    drawRows();
    palette.showModal();
    input.focus();
  }

  input.addEventListener('input', () => {
    selected = 0;
    searchPeople();
    drawRows();
  });
  input.addEventListener('keydown', (event) => {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      if (rows.length) select((selected + (event.key === 'ArrowDown' ? 1 : rows.length - 1)) % rows.length);
      list.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
    } else if (event.key === 'Enter') {
      event.preventDefault();
      rows[selected]?.run();
    }
  });
  palette.addEventListener('click', (event) => {
    const box = palette.getBoundingClientRect();
    const isAround = event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom;
    if (event.target.closest('[data-ask-closes]') || (event.target === palette && isAround)) palette.close();
  });
  document.addEventListener('click', ({ target }) => {
    if (target.closest('[data-ask-opens]')) open();
  }, { signal });
  document.addEventListener('keydown', (event) => {
    if ((event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === 'j') {
      event.preventDefault();
      if (palette.open) palette.close();
      else if (!dialog.open) open();
    }
  }, { signal });

  // ── What a sentence names ────────────────────────────────────────────────
  async function read(path) {
    const response = await fetch(`${asked.api}${path}`, { headers: { Accept: 'application/json' } });
    return response.ok ? response.json() : null;
  }

  const membersNamed = async (word, limit) => (await read(`/members/search?q=${encodeURIComponent(word)}&limit=${limit}&botFilter=human`).catch(() => null))?.members ?? [];

  // The channels of the server, read once, and only when a sentence names one.
  let channels = null;
  async function channelIn(question) {
    channels ??= ((await read('/analytics/filters').catch(() => null))?.categories ?? []).flatMap((category) => category.channels.map(({ id, name }) => ({ id, name })));
    return channelMention(question, channels);
  }

  /** « Messages de Léa »: the word is checked against the members, an ordinary word points at nobody. */
  async function memberIn(question) {
    const word = memberMention(question, titles);
    if (!word || !asked.memberFile) return null;
    const found = (await membersNamed(word, 5)).find((member) => [member.displayName, member.username].some((name) => normalize(name ?? '').startsWith(word)));
    return found ? { id: found.id, name: found.displayName } : null;
  }

  /** The question asked opens its report; with no view recognized, the overview's. */
  async function ask(question, viewId = targetView(question, views), remember = true) {
    const view = views.find((each) => each.id === (viewId ?? 'overview')) ?? views[0];
    if (!view) return;
    // A new question counts on the free plan's quota; opening a report again doesn't.
    if (remember) {
      try {
        await send('POST', `${asked.api}/analytics/ask`);
      } catch (error) {
        if (!/: 402$/.test(error.message)) throw error;
        palette.close();
        notices.error(t('anx_ask_quota'));
        return;
      }
    }
    // Only the questions recognized: a failed sentence has nothing to replay.
    if (viewId !== null && remember) {
      recent = [question, ...recent.filter((each) => each !== question)].slice(0, 5);
      keep(RECENT_KEY, recent);
    }
    palette.close();
    // Whether the question was understood is counted, never its text.
    document.dispatchEvent(new CustomEvent('kotbo:counts', { detail: { event: 'palette', dimension: viewId !== null ? 'ask_hit' : 'ask_empty' } }));
    const hasChannel = /#|\b(dans|sur|in|on|salon|channel)\b/i.test(question);
    const [channel, member] = await Promise.all([hasChannel ? channelIn(question) : null, memberIn(question)]);
    const parsed = parseStatQuery(question, titles);
    const period = shown && !remember ? { period: shown.period, range: shown.range } : periodOf(parsed);
    show({ question, view, parsed, recognized: viewId !== null, channel, member, ...period });
  }

  // ── The report ───────────────────────────────────────────────────────────
  /** The period the sentence asks for, within what the plan allows; the page's otherwise. */
  function periodOf(parsed) {
    // A given period (« in January ») is a custom one, which the free plan doesn't have.
    if (parsed.range && !asked.limit) return { period: 'custom', range: parsed.range };
    if (parsed.period) return { period: asked.limit && Number(parsed.period) > asked.limit ? String(asked.limit) : parsed.period, range: null };
    return asked.period === 'custom' && asked.start && asked.end ? { period: 'custom', range: { start: asked.start, end: asked.end } } : { period: asked.period === 'custom' ? '30' : asked.period, range: null };
  }

  function requestOf({ view, parsed, channel, member, period, range }) {
    const days = range ? Math.max(1, Math.round((Date.parse(range.end) - Date.parse(range.start)) / 86_400_000) + 1) : Number(period);
    const written = range ? `startDate=${encodeURIComponent(range.start)}&endDate=${encodeURIComponent(range.end)}` : `period=${period}`;
    // The channel and the member the sentence names narrow the report, not the page.
    const filters = new URLSearchParams(asked.filters);
    if (channel) filters.set('channel', channel.id);
    if (member) filters.set('userId', member.id);
    return { view: view.id, parsed, days, query: { period: written, all: [written, filters.toString()].filter(Boolean).join('&'), includeBots: asked.includeBots } };
  }

  /** Where the report leads: its view, with its period. */
  function addressOf({ view, period, range }) {
    const address = new URL(view.href, location.href);
    if (range) {
      address.searchParams.set('period', 'custom');
      address.searchParams.set('from', range.start);
      address.searchParams.set('to', range.end);
    } else if (period !== '30') address.searchParams.set('period', period);
    return address.href;
  }

  function chartOf(chart, isCompared) {
    const { width, height, now, before } = curvesOf(chart, isCompared);
    const written = (points) => points.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(' ');
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('viewBox', `0 0 ${width} ${height}`);
    svg.setAttribute('role', 'img');
    svg.setAttribute('aria-label', `${chart.label} : ${chart.format(Math.min(...chart.values))} – ${chart.format(Math.max(...chart.values))}`);
    const line = (points, attributes) => {
      const drawn = document.createElementNS('http://www.w3.org/2000/svg', 'polyline');
      for (const [name, value] of Object.entries({ points: written(points), fill: 'none', 'stroke-linejoin': 'round', ...attributes })) drawn.setAttribute(name, value);
      return drawn;
    };
    if (isCompared) svg.append(line(before, { stroke: 'var(--on-surface-variant)', 'stroke-width': 2, 'stroke-dasharray': '6 5' }));
    svg.append(line(now, { stroke: 'var(--series-1)', 'stroke-width': 3, 'stroke-linecap': 'round' }));
    const caption = isCompared && el('figcaption', '', el('span', '', el('i', 'ask-report__series'), chart.label), el('span', '', el('i', ''), t('anx_ask_before')));
    return el('figure', 'trend-chart', svg, caption || null);
  }

  const isCompared = ({ found, parsed }) => Boolean(found?.chart?.previous) && (asked.compare || parsed.compare);

  /** The report shown as text: the channel and the member that narrow it are said. */
  const summary = () => reportToText(shown.question, shown.found, [shown.channel && `<#${shown.channel.id}>`, shown.member && `<@${shown.member.id}>`].filter(Boolean));

  const showSharing = startSharing({
    dialog,
    body,
    api: asked.api,
    t,
    read,
    current: () => ({ question: shown?.question, found: shown?.found, isCompared: Boolean(shown) && isCompared(shown) }),
    textOf: summary,
  });

  function alertOf({ parsed, channel, question }) {
    const rule = asked.mayAlert ? parsed.alert : null;
    if (!rule) return null;
    const isShare = rule.condition === 'drop_pct' || rule.condition === 'rise_pct';
    const metrics = { messages: 'anx_metric_messages', activeMembers: 'anx_alert_m_active', voiceMinutes: 'anx_alert_m_voice', joins: 'anx_live_joins', leaves: 'anx_growth_left', netJoins: 'anx_metric_net_joins', sanctions: 'anx_fact_sanctions', unansweredRate: 'anx_resp_unanswered' };
    const conditions = { drop_pct: 'anx_alert_c_drop', rise_pct: 'anx_alert_c_rise', above: 'anx_alert_c_above', below: 'anx_alert_c_below' };
    const windows = { hour: 'anx_alert_w_hour', day: 'anx_alert_w_day', week: 'anx_alert_w_week' };
    const sentence = t('anx_alert_sentence', {
      metric: t(metrics[rule.metric]).toLowerCase(),
      where: channel ? ` ${t('anx_alert_in', { channel: `#${channel.name}` })}` : '',
      condition: t(conditions[rule.condition]).toLowerCase(),
      threshold: `${rule.threshold}${isShare ? ' %' : ''}`,
      window: t(windows[rule.window]).toLowerCase(),
    });
    const button = el('button', 'btn btn-primary btn-md', t('anx_ask_alert_go'));
    button.type = 'button';
    // The form of the alerts opens already filled (`alert_rules.js`).
    button.addEventListener('click', () => {
      try { sessionStorage.setItem(DRAFT_KEY, JSON.stringify({ name: question.slice(0, 60), ...rule, channelId: channel?.id ?? null })); } catch { /* storage refused: the form opens empty */ }
      isLeaving = true;
      location.assign(views.find((view) => view.id === 'alerts').href);
    });
    return el('div', 'ask-report__alert', el('div', '', el('strong', '', t('anx_ask_alert_title')), sentence, el('small', '', t('anx_ask_alert_hint'))), button);
  }

  function periodPicker(report) {
    const periods = PERIODS.filter(([value]) => !asked.limit || Number(value) <= asked.limit);
    if (FIXED.includes(report.view.id) || report.range || periods.length < 2) return null;
    const picker = el('fieldset', 'segmented', el('legend', 'segmented__legend', t('anx_ask_period')), ...periods.map(([value, key]) => {
      const radio = Object.assign(el('input', 'segmented__input'), { type: 'radio', name: 'ask-period', value, checked: value === report.period });
      radio.addEventListener('change', () => show({ ...report, period: value, found: undefined, failed: undefined }));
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
    const { question, view, parsed, recognized, channel, member, range, found, failed } = shown;
    dialog.querySelector('#ask-report-title').textContent = question;
    dialog.querySelector('[data-ask-about]').textContent = view.section === view.title ? view.title : `${view.section} · ${view.title}`;
    dialog.querySelector('[data-ask-goes]').textContent = t('anx_ask_go', { view: view.title });
    dialog.querySelector('[data-ask-pins] span').textContent = t(pinned.includes(question) ? 'anx_ask_unpin' : 'anx_ask_pin');
    dialog.querySelector('[data-ask-copies]').disabled = !found;
    showSharing();
    body.setAttribute('aria-busy', String(!found && !failed));
    const scopes = [channel && t('anx_ask_scope_channel', { name: channel.name }), member && t('anx_ask_scope_member', { name: member.name }), parsed.range && range && t('anx_ask_range', { from: when(range.start), to: when(range.end) })].filter(Boolean);
    const parts = [
      !recognized && el('p', 'ask-report__note', t('anx_ask_none', { query: question })),
      scopes.length && el('div', 'ask-report__scopes', ...scopes.map((scope) => el('span', 'ask-report__scope', scope))),
      alertOf(shown),
      periodPicker(shown),
    ];
    if (failed) parts.push(el('p', 'ask-report__failed', failed));
    else if (!found) parts.push(el('div', 'ask-report__loading', el('i'), el('i'), el('i')));
    else {
      const next = (found.next ?? []).flatMap((id) => views.find((each) => each.id === id) ?? []);
      parts.push(
        found.note && el('p', 'ask-report__note', found.note),
        found.headline && el('div', '', el('p', 'ask-report__label', found.headline.label), el('p', 'ask-report__figure', found.headline.value), found.headline.sub ? el('p', 'ask-report__label', found.headline.sub) : null),
        found.insights?.length && el('ul', 'ask-report__insights', ...found.insights.map((line) => el('li', '', line))),
        found.chart && chartOf(found.chart, isCompared(shown)),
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

  /** Shows `report`, and reads what it doesn't have yet. */
  function show(report) {
    shown = report;
    draw();
    if (!dialog.open) dialog.showModal();
    if (report.found || report.failed) return;
    buildReport(requestOf(report))
      .then((found) => ({ found }), (error) => ({ failed: error.message || t('an_error_generic') }))
      .then((result) => {
        // Another question, or another period, may have been asked meanwhile.
        if (shown !== report) return;
        shown = { ...report, ...result };
        draw();
      });
  }

  dialog.querySelector('[data-ask-pins]').addEventListener('click', () => {
    const { question } = shown;
    pinned = pinned.includes(question) ? pinned.filter((each) => each !== question) : [question, ...pinned].slice(0, 10);
    keep(PINNED_KEY, pinned);
    draw();
  });
  dialog.querySelector('[data-ask-copies]').addEventListener('click', async ({ currentTarget }) => {
    if (!shown?.found) return;
    try {
      await navigator.clipboard.writeText(summary());
      const label = currentTarget.lastChild;
      const usual = label.textContent;
      label.textContent = t('anx_ask_copied');
      setTimeout(() => { label.textContent = usual; }, 2000);
    } catch {
      notices.error(t('common_error'));
    }
  });
  // Closed, one way or another: the page shows the view, with the report's period.
  dialog.addEventListener('close', () => {
    if (isLeaving || !shown) return;
    try { sessionStorage.setItem(LANDED_KEY, '1'); } catch { /* storage refused: the view isn't circled */ }
    location.assign(addressOf(shown));
  });
}

// The view a report led to: the page goes down to it and circles it a moment.
function land() {
  try {
    if (!sessionStorage.getItem(LANDED_KEY)) return;
    sessionStorage.removeItem(LANDED_KEY);
  } catch {
    return;
  }
  const block = document.querySelector('.anx-block');
  if (!block) return;
  const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches;
  // The bar of the categories and its filters stay stuck on top.
  block.classList.add('ask-landing');
  block.scrollIntoView({ behavior: isStill ? 'auto' : 'smooth', block: 'start' });
  // The first block of the view, circled inwards: outwards, the page would crop it.
  const target = block.children[1] ?? block;
  target.classList.add('ask-landed');
  target.addEventListener('animationend', () => target.classList.remove('ask-landed'), { once: true });
}

let started = null;
let ending = null;

/** Follows the dialogs of the page: new ones once htmx drew their part again. */
function startAgain() {
  const palette = document.getElementById('ask-palette');
  const dialog = document.getElementById('ask-report');
  if (palette === started) return;
  ending?.abort();
  started = palette;
  if (!palette || !dialog) return;
  ending = new AbortController();
  start(palette, dialog, ending.signal);
}

startAgain();
if (started) land();
document.addEventListener('kotbo:added', startAgain);
