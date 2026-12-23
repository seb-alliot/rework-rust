// The simulator of the filters: what the form sends, and the report the bot
// answers, drawn in the parts the page holds hidden.
import { notices } from 'kotbo/notices';

const form = document.getElementById('sim-form');
const texts = JSON.parse(document.querySelector('[data-sim-texts]').textContent);
const locale = document.documentElement.lang || undefined;
const kind = form.dataset.simKind;

const say = (name, values = {}) => (texts[name] ?? name).replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');
const count = (value) => Number(value ?? 0).toLocaleString(locale);
const lines = (text) => String(text ?? '').split('\n').map((line) => line.trim().toLowerCase()).filter(Boolean);
const element = (tag, className, content) => {
  const made = document.createElement(tag);
  if (className) made.className = className;
  if (content !== undefined) made.textContent = content;
  return made;
};

/** The rule as the form holds it. */
function ruleOf(body) {
  const rule = { kind };
  for (const field of form.querySelectorAll('[name]:not([data-unsent]):not([name=days])')) {
    rule[field.name] = 'simLines' in field.dataset ? lines(field.value) : body[field.name];
  }
  return rule;
}

form.addEventListener('kotbo:write', ({ detail }) => {
  const [body] = detail.bodies;
  const baseline = form.elements.compare.checked && form.dataset.baseline ? JSON.parse(form.dataset.baseline) : null;
  detail.bodies = [{ rule: ruleOf(body), baseline, days: Number(body.days ?? 7), tz: Intl.DateTimeFormat().resolvedOptions().timeZone }];
});

// « Appliquer » writes the rule's settings in the filters, turned on.
const SETTINGS = {
  spam: ({ limit, intervalSeconds }) => ({ spamEnabled: true, spamLimit: limit, spamIntervalSeconds: intervalSeconds }),
  links: ({ whitelist }) => ({ linksEnabled: true, linksWhitelist: whitelist }),
  caps: ({ thresholdPercent, minLength }) => ({ capsEnabled: true, capsThresholdPercent: thresholdPercent, capsMinLength: minLength }),
  emojis: ({ limit }) => ({ emojisEnabled: true, emojisLimit: limit }),
  mentions: ({ limit }) => ({ mentionsEnabled: true, mentionsLimit: limit }),
  keywords: ({ keywords, allowList }) => ({ customWordsEnabled: true, customWords: keywords, customWordsAllowList: allowList }),
};
document.querySelector('[data-sim-apply]')?.addEventListener('kotbo:write', ({ detail }) => {
  detail.bodies = [SETTINGS[kind](ruleOf(detail.bodies[0]))];
});

// ── The report ──────────────────────────────────────────
const report = document.querySelector('[data-sim-report]');
let shown = null;
let tab = 'all';

const day = (key) => new Date(`${key}T12:00:00Z`).toLocaleDateString(locale, { day: 'numeric', month: 'short' });
const moment = (iso) => new Date(iso).toLocaleString(locale, { day: '2-digit', month: 'short', hour: '2-digit', minute: '2-digit' });

function kpi(label, value, hint) {
  const tile = element('div', 'sim-kpi');
  tile.append(element('span', 'sim-kpi__label', label), element('span', 'sim-kpi__value', value), element('span', 'sim-kpi__hint', hint));
  return tile;
}

function callout(name, text) {
  const part = document.querySelector(`[data-sim-callout="${name}"]`);
  part.hidden = text === null;
  if (text) part.querySelector('.callout__text').textContent = text;
}

function barList(items) {
  if (!items.length) return element('p', 'analytics-bar-list__empty', say('sim_none'));
  const most = Math.max(1, ...items.map((item) => item.value));
  const list = element('ul', 'analytics-bar-list');
  for (const item of items) {
    const row = element('li', 'analytics-bar-list__item');
    const heading = element('div', 'analytics-bar-list__heading');
    const label = element('span', 'analytics-bar-list__label', item.label);
    if (item.sub) label.append(element('small', 'analytics-bar-list__sub', item.sub));
    heading.append(label, element('span', 'analytics-bar-list__value', count(item.value)));
    const track = element('span', 'analytics-bar-list__track');
    const fill = element('span', 'analytics-bar-list__fill');
    fill.style.width = `${(item.value / most) * 100}%`;
    fill.style.background = 'var(--series-1)';
    track.append(fill);
    row.append(heading, track);
    list.append(row);
  }
  return list;
}

/** The text of `sample`, its matching passages marked. */
function content(sample) {
  const text = element('p', 'sim-sample__content');
  let cursor = 0;
  for (const [start, end] of [...sample.highlights].sort((a, b) => a[0] - b[0])) {
    if (start < cursor) continue;
    if (start > cursor) text.append(sample.content.slice(cursor, start));
    text.append(element('mark', '', sample.content.slice(start, end)));
    cursor = end;
  }
  if (cursor < sample.content.length) text.append(sample.content.slice(cursor));
  return text;
}

/** Adds the first passage found to the allowed ones, then plays the rule again. */
function allow(sample) {
  const [start, end] = sample.highlights[0] ?? [0, 0];
  const passage = sample.content.slice(start, end).toLowerCase().trim();
  const field = form.elements.allowList;
  if (!passage || !field) return;
  const current = lines(field.value);
  if (!current.includes(passage)) field.value = [...current, passage].join('\n');
  notices.info(say('sim_allowed', { word: passage }));
  form.requestSubmit();
}

function drawSamples() {
  const { draft, diff } = shown;
  const samples = tab === 'added' ? diff?.addedSamples ?? [] : tab === 'removed' ? diff?.removedSamples ?? [] : draft.samples;
  const place = document.querySelector('[data-sim-samples]');
  place.replaceChildren();
  if (!samples.length) {
    const empty = element('div', 'sim-empty');
    empty.append(element('p', 'sim-empty__title', say('sim_no_match')), element('p', 'sim-hint', say('sim_no_match_desc')));
    place.append(empty);
    return;
  }
  const list = element('ul', 'sim-samples');
  for (const sample of samples) {
    const row = element('li', 'sim-sample');
    if (sample.authorAvatar) {
      const avatar = element('img', 'sim-sample__avatar');
      avatar.src = sample.authorAvatar;
      avatar.alt = '';
      avatar.loading = 'lazy';
      row.append(avatar);
    } else row.append(element('span', 'sim-sample__avatar'));
    const body = element('div', 'sim-sample__body');
    const head = element('div', 'sim-sample__head');
    head.append(element('b', '', sample.authorName), element('span', '', `#${sample.channelName} · ${moment(sample.createdAt)}`));
    if (sample.deleted) head.append(element('span', 'sim-sample__deleted', `· ${say('sim_deleted')}`));
    const foot = element('div', 'sim-sample__foot');
    foot.append(element('span', '', sample.detail));
    if (sample.falsePositiveHint) foot.append(element('span', 'sim-sample__hint', `${say('sim_fp_prefix')} ${sample.falsePositiveHint}`));
    const link = element('a', '', say('sim_open_discord'));
    link.href = `https://discord.com/channels/${form.dataset.guild}/${sample.channelId}/${sample.messageId}`;
    link.target = '_blank';
    link.rel = 'noopener';
    foot.append(link);
    if (kind === 'keywords' && tab !== 'removed' && sample.highlights.length) {
      const button = element('button', 'sim-sample__allow', say('sim_allow_here'));
      button.type = 'button';
      button.addEventListener('click', () => allow(sample));
      foot.append(button);
    }
    body.append(head, content(sample), foot);
    row.append(body);
    list.append(row);
  }
  place.append(list);
}

function drawTabs() {
  const tabs = document.querySelector('[data-sim-tabs]');
  const { draft, diff } = shown;
  tabs.hidden = !diff;
  tabs.replaceChildren();
  if (!diff) return;
  for (const [id, label, badge] of [['all', 'sim_tab_all', draft.matched], ['added', 'sim_tab_added', diff.added], ['removed', 'sim_tab_removed', diff.removed]]) {
    const button = element('button', 'sim-tab', say(label));
    button.type = 'button';
    button.setAttribute('role', 'tab');
    button.setAttribute('aria-selected', String(id === tab));
    if (badge) button.append(element('span', 'sim-tab__badge', count(badge)));
    button.addEventListener('click', () => {
      tab = id;
      drawTabs();
      drawSamples();
    });
    tabs.append(button);
  }
}

function draw(answer) {
  shown = answer;
  tab = 'all';
  const { draft, diff, window: period } = answer;
  document.querySelector('[data-sim-waiting]').hidden = true;
  report.hidden = false;
  const perDay = (draft.matched / Math.max(1, period.days)).toLocaleString(locale, { maximumFractionDigits: 1 });
  document.querySelector('[data-sim-kpis]').replaceChildren(
    kpi(say('sim_kpi_matched'), count(draft.matched), say('sim_kpi_share', { share: Number(draft.share).toLocaleString(locale) })),
    kpi(say('sim_kpi_authors'), count(draft.authors), say('sim_kpi_per_day', { count: perDay })),
    kpi(say('sim_kpi_false_positives'), count(draft.falsePositiveHints), say('sim_kpi_false_positives_hint')),
    kpi(say('sim_kpi_scanned'), count(answer.scanned), say('sim_kpi_exempted', { count: count(answer.exempted) })),
  );
  const compared = diff && say('sim_diff_body', { added: count(diff.added), removed: count(diff.removed), current: count(answer.baseline?.matched ?? 0) });
  callout('diff-warning', diff && diff.added > 0 ? compared : null);
  callout('diff-info', diff && !(diff.added > 0) ? compared : null);
  callout('approximate', answer.approximate ? '' : null);
  const short = period.firstMessageAt && new Date(period.firstMessageAt) - new Date(period.from) > 86_400_000;
  callout('truncated', answer.truncated ? say('sim_truncated', { count: count(answer.scanned) }) : null);
  callout('coverage', !answer.truncated && short ? say('sim_coverage', { date: moment(period.firstMessageAt) }) : null);

  document.querySelector('[data-sim-duration]').textContent = say('sim_by_day_desc', { ms: answer.durationMs });
  const most = Math.max(1, ...draft.byDay.map((one) => one.count));
  document.querySelector('[data-sim-days]').replaceChildren(...draft.byDay.map((one) => {
    const bar = element('div', 'sim-bar');
    bar.title = `${day(one.date)} : ${one.count}`;
    const fill = element('span', 'sim-bar__fill');
    fill.style.height = `${one.count === 0 ? 0 : Math.max(4, (one.count / most) * 100)}%`;
    bar.append(fill);
    return bar;
  }));
  const ends = document.querySelector('[data-sim-days-ends]');
  ends.replaceChildren(...(draft.byDay.length ? [element('span', '', day(draft.byDay[0].date)), element('span', '', day(draft.byDay.at(-1).date))] : []));

  document.querySelector('[data-sim-top="channels"]').replaceChildren(barList(draft.topChannels.map((one) => ({ label: `#${one.name}`, value: one.count }))));
  document.querySelector('[data-sim-top="authors"]').replaceChildren(barList(draft.topAuthors.map((one) => ({ label: one.name, value: one.count, sub: one.isStaff ? say('sim_staff') : '' }))));
  drawTabs();
  drawSamples();
}

form.addEventListener('kotbo:written', (event) => {
  // « Appliquer » is in the form too: the page reloads after it.
  if (event.target !== form) return;
  event.preventDefault();
  draw(event.detail.answer);
});
