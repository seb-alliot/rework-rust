// The small report of a question: for each view of Analytics, a large figure,
// its curve, a few marks and a ranking, composed from the answers of the API.
// No language model: each view has its recipe.
//   report: { headline?, chart?, facts, lists, insights?, next?, note? }
//   chart: { label, dates, values, previous?, format }
//   an item of a list may `open` a member's file or a channel, and have a `mention`,
//   which takes the place of its name in the text; `refs`: the mentions of the names
//   the insights cite
import { activityReportOf } from './report/activity.js';
import { exchangeReports } from './report/exchanges.js';
import { figuresOf } from './report/figures.js';
import { memberReports } from './report/members.js';
import { readingsOf } from './report/readings.js';
import { serverReports } from './report/server.js';

/** Where a report leads next. */
const FOLLOW_UPS = {
  overview: ['weekly', 'pulse', 'growth'],
  messages: ['heatmap', 'channel-health', 'members'],
  voice: ['heatmap', 'members', 'channels'],
  members: ['engagement', 'lifecycle', 'concentration'],
  channels: ['channel-health', 'responses', 'heatmap'],
  growth: ['funnel', 'churn', 'cohorts'],
  heatmap: ['messages', 'engagement'],
  weekly: ['messages', 'growth', 'moderation'],
  pulse: ['engagement', 'channel-health', 'climate'],
  engagement: ['lifecycle', 'cohorts', 'churn'],
  lifecycle: ['churn', 'ghosts', 'engagement'],
  churn: ['lifecycle', 'ghosts', 'funnel'],
  funnel: ['cohorts', 'growth', 'ghosts'],
  cohorts: ['funnel', 'churn'],
  'channel-health': ['channels', 'responses', 'messages'],
  responses: ['channel-health', 'staff', 'tickets'],
  moderation: ['mod-advanced', 'climate', 'staff'],
  climate: ['moderation', 'channel-health'],
  tickets: ['responses', 'staff', 'performance'],
  staff: ['tickets', 'performance', 'moderation'],
  content: ['emojis', 'gifs', 'sites'],
  commands: ['members', 'engagement'],
};

/**
 * The recipes, for a server: `api` is where its data is read, `site` where
 * its website's is, `texts` the texts by key, `zone` its time zone.
 * `request`: `{ view, parsed, query, days }`, where `query` holds the period
 * (`period`), the period and the filters (`all`), and `includeBots`.
 */
export function reportsOf({ api, site, texts, zone }) {
  const figures = figuresOf(texts);
  const kit = { ...figures, ...readingsOf({ api, site, zone, t: figures.t }) };
  const recipes = { ...exchangeReports(kit), ...memberReports(kit), ...serverReports(kit) };
  const activityReport = activityReportOf(kit);

  /** Views without a recipe of their own (overview, messages, voice, live, comparison, channels…) are read on the activity. */
  async function buildReport(request) {
    const report = await (recipes[request.view] ?? activityReport)(request);
    return { ...report, next: FOLLOW_UPS[request.view]?.filter((id) => id !== request.view) };
  }

  return { buildReport };
}
