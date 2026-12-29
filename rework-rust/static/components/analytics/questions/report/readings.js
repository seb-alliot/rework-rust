// What the reports of a question read, from the API of the statistics.
import { read } from 'kotbo/read';

/** `api`: where the server's data is read; `site`: its website's; `zone`: its time zone. */
export function readingsOf({ api, site, zone, t }) {
  /** Throws what the member is told. */
  const readOrSay = (address) => read(address).catch(({ explained, reason }) => {
    throw new Error(explained ?? reason ?? t('an_error_generic'));
  });
  const at = (path, query = '') => readOrSay(`${api}${path}${query ? `?${query}` : ''}`);
  const tz = `tz=${encodeURIComponent(zone)}`;
  const fetchActivityAnalytics = (query) => at('/analytics/activity', query.all);
  const fetchActivityRankings = (query, metric, dimension, limit) => at('/analytics/activity/rankings', `${query.all}&metric=${metric}&dimension=${dimension}&limit=${limit}`);
  const fetchChannelHealthReport = (query) => at('/analytics/conversation/channel-health', query.period);
  const fetchHeatmapComparison = (query, days) => at('/analytics/heatmap', `${query.period.startsWith('startDate') ? query.period : `days=${days}`}&compare=1&${tz}`);
  const fetchContentAnalytics = (query) => at('/analytics/content', query.all);
  const fetchModerationTrends = (query) => at('/analytics/insights/moderation', query.period);
  const fetchStaffInsights = (query) => at('/analytics/insights/staff', `${query.period}&${tz}`);
  const fetchLifecycle = (query) => at('/analytics/audience/lifecycle', query.all);
  const fetchConversationNetwork = (query) => at('/analytics/conversation/network', query.all);
  const fetchWeeklyComparison = () => at('/analytics/weekly-comparison');
  const fetchPulseData = () => at('/pulse');
  const fetchCommandAnalytics = (query) => at('/analytics/commands/stats', query.period);
  const fetchEngagement = (query) => at('/analytics/audience/engagement', query.all);
  const fetchOnboardingFunnel = (query) => at('/analytics/audience/funnel', query.all);
  const fetchActivityCohorts = (query) => at('/analytics/audience/cohorts', query.all);
  const fetchResponseTimes = (query) => at('/analytics/conversation/responses', query.all);
  const fetchMentionImpact = (query) => at('/analytics/conversation/mentions', query.all);
  const fetchConcentration = (query, metric) => at('/analytics/conversation/concentration', `${query.all}&metric=${metric}`);
  const fetchRisingWords = (query) => at('/analytics/insights/words', query.period);
  const fetchReactionRoleAnalytics = (query) => at('/analytics/reaction-roles/stats', query.period);
  const fetchBoostAnalytics = (days) => at('/analytics/boosts', `days=${days}`);
  const fetchServerTagAnalytics = (query) => at('/analytics/server-tags', query.includeBots ? 'includeBots=1' : '');
  const fetchGhostOverview = () => at('/ghost-members');
  const fetchClimateAnalytics = (query) => at('/analytics/climate', query.period);
  const fetchSiteAnalytics = (days) => readOrSay(`${site}/analytics?days=${days}`);
  const fetchAlertRules = () => at('/analytics/alerts');
  const fetchReportSchedules = () => at('/analytics/reports');

  return {
    fetchActivityAnalytics, fetchActivityRankings, fetchChannelHealthReport, fetchHeatmapComparison,
    fetchContentAnalytics, fetchModerationTrends, fetchStaffInsights, fetchLifecycle,
    fetchConversationNetwork, fetchWeeklyComparison, fetchPulseData, fetchCommandAnalytics, fetchEngagement,
    fetchOnboardingFunnel, fetchActivityCohorts, fetchResponseTimes, fetchMentionImpact,
    fetchConcentration, fetchRisingWords,
    fetchReactionRoleAnalytics, fetchBoostAnalytics, fetchServerTagAnalytics, fetchGhostOverview,
    fetchClimateAnalytics, fetchSiteAnalytics, fetchAlertRules, fetchReportSchedules,
  };
}
