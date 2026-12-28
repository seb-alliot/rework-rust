// The reports on the running of the server: week, pulse, commands, team, website, alerts.
import { labeled } from 'kotbo/labeled';

/** Each view with its recipe; `kit`: what `figures.js` and `readings.js` give. */
export function serverReports(kit) {
  const {
    t, fmtDuration, scoreLabel, DIMENSIONS, minutes, num, pctOrDash, trend, fact, compared, list, item,
    member, empty, required, fetchModerationTrends, fetchStaffInsights, fetchWeeklyComparison, fetchPulseData,
    fetchCommandAnalytics, fetchReactionRoleAnalytics, fetchSiteAnalytics, fetchAlertRules,
    fetchReportSchedules,
  } = kit;

  async function moderationReport({ query }) {
    const data = required(await fetchModerationTrends(query));
    const types = { WARN: 'anx_mod_warn', TIMEOUT: 'anx_mod_timeout', KICK: 'anx_mod_kick', SOFTBAN: 'anx_mod_softban', TEMPBAN: 'anx_mod_tempban', BAN: 'anx_mod_ban' };
    const values = data.byType.dates.map((_, i) => data.byType.series.reduce((s, type) => s + (type.values[i] ?? 0), 0));
    return {
      headline: compared(t('anx_fact_sanctions'), data.total, data.previousTotal),
      insights: trend(t('anx_fact_sanctions'), data.total, data.previousTotal),
      chart: data.byType.dates.length > 1 ? { label: t('anx_fact_sanctions'), dates: data.byType.dates, values, format: num } : undefined,
      facts: [fact(t('anx_modt_sanctioned'), data.recidivism.sanctioned), fact(t('anx_modt_recidivism'), pctOrDash(data.recidivism.rate)), fact(t('anx_modt_delay'), fmtDuration(data.reportDelay.medianSec))],
      lists: [
        list(t('anx_modt_by_type'), data.byType.series.map((type) => item(type.type, types[type.type.toUpperCase()] ? t(types[type.type.toUpperCase()]) : type.type, type.total))),
        list(t('anx_modt_moderators'), data.moderators.slice(0, 5).map((p) => member(p.userId, p.name, p.count))),
      ],
    };
  }

  async function staffReport({ query }) {
    const data = required(await fetchStaffInsights(query));
    const desk = data.tickets;
    return {
      headline: compared(t('anx_staff_opened'), desk.opened, desk.previousOpened),
      insights: trend(t('anx_staff_opened'), desk.opened, desk.previousOpened),
      facts: [fact(t('anx_staff_first'), fmtDuration(desk.firstResponseMedianSec)), fact(t('anx_staff_within1h'), pctOrDash(desk.within1h)), fact(t('anx_staff_resolution'), fmtDuration(desk.resolutionMedianSec)), fact(t('anx_staff_unresolved'), desk.unresolved)],
      lists: [list(t('anx_section_staff'), [...data.staff].sort((a, b) => b.closed - a.closed).slice(0, 5).map((s) => member(s.userId, s.name, s.closed, labeled(t('anx_staff_first_short'), fmtDuration(s.firstResponseMedianSec)))))],
    };
  }

  return {
    moderation: moderationReport,
    'mod-advanced': moderationReport,
    staff: staffReport,
    performance: staffReport,
    tickets: staffReport,

    weekly: async () => {
      const data = required(await fetchWeeklyComparison());
      const now = data.thisWeek;
      const before = data.lastWeekToDate;
      return {
        headline: compared(t('anx_kpi_messages'), now.messages, before.messages),
        facts: [compared(t('anx_alert_m_voice'), now.voiceMinutes, before.voiceMinutes, minutes), compared(t('anx_live_joins'), now.joins, before.joins), compared(t('anx_growth_left'), now.leaves, before.leaves), compared(t('anx_fact_sanctions'), now.sanctions, before.sanctions)],
        lists: [],
      };
    },

    pulse: async () => {
      const data = required(await fetchPulseData());
      if (!data.hasData) return empty(t('anx_ask_empty'));
      return {
        headline: fact(t('an_tab_pulse'), `${data.current.score}/100`, scoreLabel(data.current.score)),
        chart: data.history.length > 1 ? { label: t('an_tab_pulse'), dates: data.history.map((p) => p.dateKey), values: data.history.map((p) => p.score), format: num } : undefined,
        facts: DIMENSIONS.map((d) => fact(d.label(), `${data.current[d.field]}/100`)),
        lists: [],
      };
    },

    commands: async ({ query }) => {
      const data = required(await fetchCommandAnalytics(query));
      return {
        headline: compared(t('anx_cmd_uses'), data.totals.uses, data.totals.previousUses),
        insights: trend(t('anx_cmd_uses'), data.totals.uses, data.totals.previousUses),
        chart: data.daily.length > 1 ? { label: t('anx_cmd_uses'), dates: data.daily.map((d) => d.dateKey), values: data.daily.map((d) => d.uses), previous: data.daily.map((d) => d.previous), format: num } : undefined,
        facts: [compared(t('anx_cmd_users'), data.totals.users, data.totals.previousUsers), fact(t('anx_cmd_distinct'), data.totals.commands), fact(t('anx_cmd_error_rate'), pctOrDash(data.totals.errorRate))],
        lists: [list(t('an_tab_commands'), data.commands.slice(0, 5).map((c) => item(c.name, `/${c.name}`, c.uses))), list(t('anx_cmd_top_users'), data.topUsers.slice(0, 3).map((u) => member(u.userId, u.name, u.uses)))],
      };
    },

    'reaction-roles': async ({ query }) => {
      const data = required(await fetchReactionRoleAnalytics(query));
      return {
        headline: compared(t('anx_rr_added'), data.totals.added, data.totals.previousAdded),
        insights: trend(t('anx_rr_added'), data.totals.added, data.totals.previousAdded),
        chart: data.daily.length > 1 ? { label: t('anx_rr_added'), dates: data.daily.map((d) => d.dateKey), values: data.daily.map((d) => d.added), previous: data.daily.map((d) => d.previousAdded), format: num } : undefined,
        facts: [compared(t('anx_rr_removed'), data.totals.removed, data.totals.previousRemoved), fact(t('anx_rr_net'), data.totals.net)],
        lists: [list(t('anx_tab_reaction_roles'), data.roles.slice(0, 5).map((r) => item(`${r.menuId}-${r.roleId}`, r.roleName ?? t('anx_rr_role_deleted'), r.added)))],
      };
    },

    website: async ({ days }) => {
      const { report } = required(await fetchSiteAnalytics(days));
      return {
        headline: compared(t('ste_views'), report.totals.views, report.previous.views),
        insights: [...trend(t('ste_views'), report.totals.views, report.previous.views), ...trend(t('ste_visitors'), report.totals.visitors, report.previous.visitors)],
        chart: report.daily.length > 1 ? { label: t('ste_views'), dates: report.daily.map((d) => d.date), values: report.daily.map((d) => d.views), format: num } : undefined,
        facts: [compared(t('ste_visitors'), report.totals.visitors, report.previous.visitors)],
        lists: [list(t('ste_top_pages'), report.pages.slice(0, 5).map((p) => item(p.path, p.path, p.views)))],
      };
    },

    alerts: async () => {
      const { rules, events } = required(await fetchAlertRules());
      return {
        headline: fact(t('anx_tab_alerts'), rules.filter((r) => r.enabled).length),
        facts: [],
        lists: [list(t('anx_tab_alerts'), rules.slice(0, 6).map((r) => item(r.id, r.name, events.filter((e) => e.ruleId === r.id).length)))],
      };
    },

    reports: async () => {
      const { schedules } = required(await fetchReportSchedules());
      return { headline: fact(t('anx_tab_reports'), schedules.filter((s) => s.enabled).length), facts: [], lists: [] };
    },
  };
}
