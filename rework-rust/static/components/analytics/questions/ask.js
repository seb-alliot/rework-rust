// « Ask your question » (Ctrl J): the search of the statistics, like a command
// palette. Any question opens a small report; closing it leads to the
// statistic it is about, circled for a moment on its page.
//   <dialog id="ask-palette" data-ask='{"api", "views", "period", "texts", …}'>
//   <dialog id="ask-report">
// The report has its own period, set by the sentence or by its picker: the
// page takes it when the report is closed.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { readOrNull } from 'kotbo/read';
import { send } from 'kotbo/send';
import { openPage } from 'kotbo/show';
import { PINNED_KEY, RECENT_KEY, keep, kept } from './ask/kept_questions.js';
import { land, willLand } from './ask/landing.js';
import { startPalette } from './ask/palette.js';
import { reportView } from './ask/report_view.js';
import { analysisText, analyse } from './ask/written_analysis.js';
import { reportsOf } from './report.js';
import { reportToText } from './report/text.js';
import { startSharing } from './share.js';
import { parseStatQuery, targetView, titleWords } from './words.js';
import { channelMention, memberMention } from './words/names.js';
import { normalize } from './words/spelling.js';

/** `signal`: ends with the page's part these two dialogs are in. */
function start(palette, dialog, signal) {
  const asked = JSON.parse(palette.dataset.ask);
  const { views, texts } = asked;
  const t = (key, values = {}) => (texts[key] ?? key).replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');
  const { buildReport } = reportsOf(asked);
  const titles = titleWords(views);
  const body = dialog.querySelector('[data-ask-report]');
  const fileOf = (id) => asked.memberFile?.replace(asked.memberMark, encodeURIComponent(id));

  // What the parts of `ask/` share. `shown`: the report on the screen, `{ question, view,
  // parsed, recognized, channel, member }`, with its period and what it found.
  const desk = { recent: kept(RECENT_KEY, 5), pinned: kept(PINNED_KEY, 10), shown: null, isLeaving: false };

  // ── What a sentence names ────────────────────────────────────────────────
  const membersNamed = async (word, limit) => (await readOrNull(`${asked.api}/members/search?q=${encodeURIComponent(word)}&limit=${limit}&botFilter=human`))?.members ?? [];

  // The channels of the server, read once, and only when a sentence names one.
  let channels = null;
  async function channelIn(question) {
    channels ??= ((await readOrNull(`${asked.api}/analytics/filters`))?.categories ?? []).flatMap((category) => category.channels.map(({ id, name }) => ({ id, name })));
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
      desk.recent = [question, ...desk.recent.filter((each) => each !== question)].slice(0, 5);
      keep(RECENT_KEY, desk.recent);
    }
    palette.close();
    // Whether the question was understood is counted, never its text.
    document.dispatchEvent(new CustomEvent('kotbo:counts', { detail: { event: 'palette', dimension: viewId !== null ? 'ask_hit' : 'ask_empty' } }));
    const hasChannel = /#|\b(dans|sur|in|on|salon|channel)\b/i.test(question);
    const [channel, member] = await Promise.all([hasChannel ? channelIn(question) : null, memberIn(question)]);
    const parsed = parseStatQuery(question, titles);
    const period = desk.shown && !remember ? { period: desk.shown.period, range: desk.shown.range } : periodOf(parsed);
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

  const isCompared = ({ found, parsed }) => Boolean(found?.chart?.previous) && (asked.compare || parsed.compare);

  /** The report shown as text, with what the AI said of it: the channel and the member that narrow it are said. */
  const summary = () => analysisText(reportToText(desk.shown.question, desk.shown.found, [desk.shown.channel && `<#${desk.shown.channel.id}>`, desk.shown.member && `<@${desk.shown.member.id}>`].filter(Boolean)), desk.shown.analysis, t);

  const showSharing = startSharing({
    dialog,
    body,
    api: asked.api,
    t,
    current: () => ({ question: desk.shown?.question, found: desk.shown?.found, isCompared: Boolean(desk.shown) && isCompared(desk.shown) }),
    textOf: summary,
  });

  const draw = reportView({ dialog, body, desk, asked, t, fileOf, isCompared, show, ask, showSharing });

  /** Shows `report`, and reads what it doesn't have yet. */
  function show(report) {
    desk.shown = report;
    draw();
    if (!dialog.open) dialog.showModal();
    if (report.found || report.failed) return;
    buildReport(requestOf(report))
      .then((found) => ({ found }), (error) => ({ failed: error.message || t('an_error_generic') }))
      .then((result) => {
        // Another question, or another period, may have been asked meanwhile.
        if (desk.shown !== report) return;
        desk.shown = { ...report, ...result };
        draw();
        comment(desk.shown);
      });
  }

  /** The analysis of the AI comes after the figures, which are read without it. */
  function comment(report) {
    const { found, question, member } = report;
    if (!found?.headline && !found?.facts.length) return;
    const showAnalysis = (analysis) => {
      if (desk.shown.found !== found) return;
      desk.shown = { ...desk.shown, analysis };
      draw();
    };
    showAnalysis({ isLoading: true });
    analyse({ api: asked.api, question, found, members: member ? [member.name] : [] })
      .then((written) => showAnalysis(written && { written }), (error) => showAnalysis({ failed: error.reason || t('common_error') }));
  }

  dialog.querySelector('[data-ask-pins]').addEventListener('click', () => {
    const { question } = desk.shown;
    desk.pinned = desk.pinned.includes(question) ? desk.pinned.filter((each) => each !== question) : [question, ...desk.pinned].slice(0, 10);
    keep(PINNED_KEY, desk.pinned);
    draw();
  });
  dialog.querySelector('[data-ask-copies]').addEventListener('click', async ({ currentTarget }) => {
    if (!desk.shown?.found) return;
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
    if (desk.isLeaving || !desk.shown) return;
    willLand();
    openPage(addressOf(desk.shown));
  });

  startPalette({ palette, desk, asked, t, signal, ask, membersNamed, fileOf, isReporting: () => dialog.open });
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
document.addEventListener('kotbo:added', startAgain);
onPage('#ask-palette', land);
