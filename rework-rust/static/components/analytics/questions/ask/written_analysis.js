// What the AI says of a report: the answer to the question, the likely causes and what to
// try. Nothing is shown when the server has no AI for its statistics.
//   analysis: { isLoading } | { failed } | { written: { summary, causes, actions } }
import { COLON } from 'kotbo/labeled';
import { send } from 'kotbo/send';
import { digestOf } from '../report/for_the_ai.js';
import { el } from './elements.js';

// The most the server takes, for the report sent and for the one copied.
const LONGEST = 8000;
const PATIENCE = 90_000;

const sectionsOf = ({ causes, actions }, t) => [
  { title: t('anx_ai_causes'), lines: causes },
  { title: t('anx_ai_actions'), lines: actions },
].filter((section) => section.lines.length);

/** Has the report `found` commented; null without AI. `members`: those the question names. */
export async function analyse({ api, question, found, members }) {
  const { text, restore } = digestOf(question, found, members);
  const locale = document.documentElement.lang === 'en' ? 'en' : 'fr';
  const tooLong = new Promise((_, reject) => { setTimeout(reject, PATIENCE, new Error('analysis: too long')); });
  const { report } = await Promise.race([send('POST', `${api}/analytics/ai-report`, { digest: text.slice(0, LONGEST), locale }), tooLong]);
  return report && { summary: restore(report.summary), causes: report.causes.map(restore), actions: report.actions.map(restore) };
}

/** Drawn under the large figure of the report. */
export function analysisOf(analysis, t) {
  if (analysis?.isLoading) return Object.assign(el('p', 'ask-report__note', t('anx_ai_loading')), { role: 'status' });
  if (analysis?.failed) return el('p', 'ask-report__note', analysis.failed);
  if (!analysis?.written) return null;
  return el('section', 'ask-report__analysis', el('h3', 'ask-report__title', t('anx_ai_title')), el('p', '', analysis.written.summary),
    ...sectionsOf(analysis.written, t).flatMap(({ title, lines }) => [el('h4', 'ask-report__title', title), el('ul', '', ...lines.map((line) => el('li', '', line)))]));
}

/** `report`, the text to copy or send, followed by the analysis if there is one. */
export function analysisText(report, analysis, t) {
  if (!analysis?.written) return report;
  const parts = sectionsOf(analysis.written, t).flatMap(({ title, lines }) => ['', `${title}${COLON}`, ...lines.map((line) => `- ${line}`)]);
  return [report, '', `${t('anx_ai_title')}${COLON}`, analysis.written.summary, ...parts].join('\n').slice(0, LONGEST);
}
