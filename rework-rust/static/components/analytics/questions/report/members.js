// The reports on the members: who stays, who leaves, who boosts, who keeps silent.

/** Each view with its recipe; `kit`: what `figures.js` and `readings.js` give. */
export function memberReports(kit) {
  const {
    t, fmtPct, num, pctOrDash, day, trend, fact, compared, list, item, member, empty, required,
    fetchLifecycle, fetchEngagement, fetchOnboardingFunnel, fetchActivityCohorts, fetchBoostAnalytics,
    fetchServerTagAnalytics, fetchGhostOverview,
  } = kit;

  async function lifecycleReport({ view, query }) {
    const data = required(await fetchLifecycle(query));
    const labels = { new: 'anx_seg_new', regular: 'anx_seg_regular', casual: 'anx_seg_casual', reactivated: 'anx_seg_reactivated', declining: 'anx_seg_declining', dormant: 'anx_seg_dormant', silent: 'anx_seg_silent' };
    const focus = view === 'churn' ? 'declining' : 'regular';
    return {
      headline: compared(t(labels[focus]), data.counts[focus] ?? 0, data.prevCounts[focus] ?? 0),
      facts: Object.keys(labels).filter((s) => s !== focus).map((s) => compared(t(labels[s]), data.counts[s] ?? 0, data.prevCounts[s] ?? 0)),
      lists: [list(t(labels[focus]), (data.lists[focus] ?? []).slice(0, 5).map((p) => member(p.userId, p.name, t('anx_fact_days', { count: p.recentDays }))))],
    };
  }

  return {
    lifecycle: lifecycleReport,
    churn: lifecycleReport,

    engagement: async ({ query }) => {
      const data = required(await fetchEngagement(query));
      const last = data.points.at(-1);
      if (!last) return empty(t('anx_ask_empty'));
      return {
        headline: compared(t('anx_eng_dau'), last.dau, last.prevDau),
        insights: [...trend(t('anx_eng_dau'), last.dau, last.prevDau), ...trend(t('anx_eng_mau'), last.mau, last.prevMau)],
        chart: data.points.length > 1 ? { label: t('anx_eng_dau'), dates: data.points.map((p) => p.dateKey), values: data.points.map((p) => p.dau), previous: data.points.map((p) => p.prevDau), format: num } : undefined,
        facts: [compared(t('anx_eng_wau'), last.wau, last.prevWau), compared(t('anx_eng_mau'), last.mau, last.prevMau), fact(t('anx_eng_stickiness'), fmtPct((last.dau / Math.max(1, last.mau)) * 100))],
        lists: [],
      };
    },

    funnel: async ({ query }) => {
      const f = required(await fetchOnboardingFunnel(query)).overall;
      const rate = (value, base) => fmtPct((value / Math.max(1, base)) * 100, 0);
      return {
        headline: fact(t('anx_funnel_joined'), f.joined),
        facts: [fact(t('anx_funnel_stayed'), f.stayed, rate(f.stayed, f.joined)), fact(t('anx_funnel_first'), f.firstMessage, rate(f.firstMessage, f.joined)), fact(t('anx_funnel_active7'), f.active7, rate(f.active7, f.eligible7)), fact(t('anx_funnel_active30'), f.active30, rate(f.active30, f.eligible30)), fact(t('anx_funnel_median_first'), f.medianDaysToFirstMessage === null ? '–' : t('anx_fact_days', { count: f.medianDaysToFirstMessage }))],
        lists: [],
      };
    },

    cohorts: async ({ query }) => {
      const data = required(await fetchActivityCohorts(query));
      const rows = data.cohorts.filter((c) => c.size > 0);
      if (rows.length === 0) return empty(t('anx_ask_empty'));
      return {
        headline: fact(t('anx_funnel_joined'), rows.reduce((s, c) => s + c.size, 0)),
        facts: [],
        lists: [list(t('anx_cohort_title'), rows.slice(-6).reverse().map((c) => {
          const kept = c.retention.filter((v) => v !== null).at(-1) ?? null;
          return item(c.week, day(c.week), c.size, pctOrDash(kept));
        }))],
      };
    },

    boosts: async ({ days }) => {
      const data = required(await fetchBoostAnalytics(days));
      const series = data.series.filter((p) => p.boostCount !== null);
      return {
        headline: fact(t('boost_kpi_boosts'), data.boostCount, t('boost_tier_label', { tier: data.tier })),
        chart: series.length > 1 ? { label: t('boost_kpi_boosts'), dates: series.map((p) => p.date), values: series.map((p) => p.boostCount ?? 0), format: num } : undefined,
        facts: [fact(t('boost_kpi_boosters'), data.boosterCount), fact(t('boost_kpi_movements'), `+${data.started} / −${data.stopped}`)],
        lists: [],
      };
    },

    'server-tags': async ({ query }) => {
      const data = required(await fetchServerTagAnalytics(query));
      return {
        headline: fact(t('anx_tags_kpi_tagged'), data.taggedMembers, fmtPct((data.taggedMembers / Math.max(1, data.totalMembers)) * 100)),
        facts: [fact(t('anx_tags_kpi_own'), data.ownGuildTagged), fact(t('anx_tags_kpi_external'), data.externalTagged), fact(t('anx_tags_kpi_servers'), data.serverCount)],
        lists: [list(t('anx_tags_servers_title'), data.servers.slice(0, 5).map((s) => item(s.guildId, s.name ?? t('anx_tags_private_server', { id: s.guildId }), s.count, s.tag ?? undefined)))],
      };
    },

    ghosts: async () => {
      const { distribution } = required(await fetchGhostOverview());
      const c = distribution.counts;
      return {
        headline: fact(t('ghost_status_inactive'), c.INACTIVE, fmtPct((c.INACTIVE / Math.max(1, distribution.total)) * 100)),
        facts: [fact(t('ghost_status_spectator'), c.SPECTATOR), fact(t('ghost_status_active'), c.ACTIVE), fact(t('ghost_status_new'), c.NEW)],
        lists: [],
      };
    },
  };
}
