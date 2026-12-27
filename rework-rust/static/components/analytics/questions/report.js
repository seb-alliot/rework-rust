// The small report of a question: for each view of Analytics, a large figure,
// its curve, a few marks and a ranking, composed from the answers of the API.
// No language model: each view has its recipe.
//   report: { headline?, chart?, facts, lists, insights?, next?, note? }
//   chart: { label, dates, values, previous?, format }
//   an item of a list may `open` a member's file or a channel, and have a `mention`,
//   which takes the place of its name in the text; `refs`: the mentions of the names
//   the insights cite
import { summarizeDays } from './words.js';

/** `value` against `previous`, in percent; null when there was nothing before. */
export function relativeDelta(value, previous) {
  if (previous === 0) return value === 0 ? 0 : null;
  return ((value - previous) / previous) * 100;
}

/**
 * The report as text, to paste or send in a channel: channels and members are Discord
 * mentions there. `scope`: the mentions that narrow the report.
 */
export function reportToText(title, report, scope = []) {
  // The longest first: `#general-fr` mustn't be taken for `#general`.
  const refs = Object.entries(report.refs ?? {}).sort(([a], [b]) => b.length - a.length);
  const mentioned = (line) => refs.reduce((text, [name, mention]) => text.replaceAll(name, () => mention), line);
  const lines = [title, ...(scope.length ? [scope.join(' · ')] : []), ''];
  if (report.headline) lines.push(`${report.headline.label} : ${report.headline.value}${report.headline.sub ? ` (${report.headline.sub})` : ''}`);
  for (const line of report.insights ?? []) lines.push(`- ${mentioned(line)}`);
  for (const f of report.facts) lines.push(`${f.label} : ${f.value}${f.sub ? ` (${f.sub})` : ''}`);
  for (const section of report.lists.filter((l) => l.items.length)) {
    lines.push('', `${section.title} :`);
    section.items.forEach((it, i) => lines.push(`${i + 1}. ${it.mention ?? it.label} : ${it.value}`));
  }
  return lines.join('\n').trim();
}

/**
 * The recipes, for a server: `api` is where its data is read, `site` where
 * its website's is, `texts` the texts by key, `zone` its time zone.
 * `request`: `{ view, parsed, query, days }`, where `query` holds the period
 * (`period`), the period and the filters (`all`), and `includeBots`.
 */
export function reportsOf({ api, site, texts, zone }) {
  const lang = document.documentElement.lang || undefined;
  const t = (key, values = {}) => (texts[key] ?? key).replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');
  const fmtNumber = (value) => value.toLocaleString(lang);
  const fmtPct = (value, digits = 1) => t('percent', { n: value.toLocaleString(lang, { maximumFractionDigits: digits }) });
  /** `40 s`, `12 min`, `3 h 05` or `3 h`. */
  function fmtDuration(seconds) {
    if (seconds === null || seconds === undefined) return '–';
    const whole = Math.max(0, Math.round(seconds));
    if (whole < 60) return t('anx_unit_seconds', { count: fmtNumber(whole) });
    if (whole < 3600) return t('anx_unit_minutes', { count: fmtNumber(Math.round(whole / 60)) });
    const left = Math.round((whole % 3600) / 60);
    return left ? t('anx_unit_hours_minutes', { hours: fmtNumber(Math.floor(whole / 3600)), minutes: String(left).padStart(2, '0') }) : t('anx_unit_hours', { count: fmtNumber(Math.floor(whole / 3600)) });
  }
  const scoreLabel = (score) => t(score >= 80 ? 'pulse_score_excellent' : score >= 60 ? 'pulse_score_good' : score >= 40 ? 'pulse_score_average' : score >= 20 ? 'pulse_score_weak' : 'pulse_score_critical');
  const DIMENSIONS = [['activityScore', 'pulse_sub_activity'], ['engagementScore', 'pulse_sub_engagement'], ['growthScore', 'pulse_sub_growth'], ['moderationScore', 'pulse_sub_moderation'], ['healthScore', 'pulse_sub_health']].map(([field, key]) => ({ field, label: () => t(key) }));

  async function read(address) {
    const response = await fetch(address, { headers: { Accept: 'application/json' } });
    const answer = await response.json().catch(() => null);
    if (!response.ok) throw new Error(answer?.message ?? answer?.error ?? t('an_error_generic'));
    return answer;
  }
  const at = (path, query = '') => read(`${api}${path}${query ? `?${query}` : ''}`);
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
  const fetchConcentration = (query, metric) => at('/analytics/conversation/concentration', `${query.all}&metric=${metric}`);
  const fetchRisingWords = (query) => at('/analytics/insights/words', query.period);
  const fetchReactionRoleAnalytics = (query) => at('/analytics/reaction-roles/stats', query.period);
  const fetchBoostAnalytics = (days) => at('/analytics/boosts', `days=${days}`);
  const fetchServerTagAnalytics = (query) => at('/analytics/server-tags', query.includeBots ? 'includeBots=1' : '');
  const fetchGhostOverview = () => at('/ghost-members');
  const fetchClimateAnalytics = (query) => at('/analytics/climate', query.period);
  const fetchSiteAnalytics = (days) => read(`${site}/analytics?days=${days}`);
  const fetchAlertRules = () => at('/analytics/alerts');
  const fetchReportSchedules = () => at('/analytics/reports');

  const minutes = (value) => (value >= 60 ? t('anx_unit_hours', { count: fmtNumber(Math.round(value / 60)) }) : t('anx_unit_minutes', { count: fmtNumber(Math.round(value)) }));
  const num = (value) => fmtNumber(Math.round(value));
  const pctOrDash = (value) => (value === null ? '–' : fmtPct(value));
  const day = (key) => new Date(`${key}T12:00:00`).toLocaleDateString(lang, { weekday: 'long', day: 'numeric', month: 'long' });

  /** « Previous period: 1,200 · +12 % » */
  function versus(value, previous, format = num) {
    const delta = relativeDelta(value, previous);
    const trend = delta === null ? '' : ` · ${delta > 0 ? '+' : ''}${fmtNumber(Math.round(delta))} %`;
    return `${t('anx_previous_period', { value: format(previous) })}${trend}`;
  }

  /** « X up by 12 % »; nothing when the previous period is empty. */
  function trend(label, value, previous) {
    const delta = relativeDelta(value, previous);
    if (delta === null) return [];
    return [Math.abs(delta) < 3 ? t('anx_ins_trend_flat', { label }) : t(delta > 0 ? 'anx_ins_trend_up' : 'anx_ins_trend_down', { label, pct: fmtNumber(Math.round(Math.abs(delta))) })];
  }

  const fact = (label, value, sub) => ({ label, value: typeof value === 'number' ? num(value) : value, sub });
  const compared = (label, value, previous, format = num) => ({ label, value: format(value), sub: versus(value, previous, format) });
  const list = (title, items) => ({ title, items });
  const item = (id, label, value, sub) => ({ id, label, value: typeof value === 'number' ? num(value) : value, sub });
  const member = (id, name, value, sub) => ({
    ...item(id, name ?? t('an_member_fallback'), value, sub),
    mention: `<@${id}>`,
    open: { kind: 'member', id, name },
  });
  const channel = (id, name, value, sub) => ({
    ...item(id, `#${name ?? id}`, value, sub),
    mention: `<#${id}>`,
    open: { kind: 'channel', id, name },
  });
  const empty = (note) => ({ facts: [], lists: [], note });
  const required = (data) => {
    if (!data) throw new Error(t('an_error_generic'));
    return data;
  };

  const metricLabel = (metric) =>
    ({
      messages: t('anx_kpi_messages'), voiceMinutes: t('anx_alert_m_voice'), activeMembers: t('anx_kpi_active_members'),
      joined: t('anx_live_joins'), left: t('anx_growth_left'), netJoins: t('anx_metric_net_joins'),
    })[metric];

  /** The measure a view shows when the question names none. */
  const VIEW_METRIC = { voice: 'voiceMinutes', members: 'activeMembers', growth: 'netJoins' };

  async function activityReport({ view, parsed, query }) {
    const asked = parsed.metric ?? VIEW_METRIC[view] ?? 'messages';
    // « The most active channels » are ranked on the messages.
    const metric = parsed.top && asked === 'activeMembers' ? 'messages' : asked;
    const joins = metric === 'joined' || metric === 'left' || metric === 'netJoins';
    const rankBy = metric === 'voiceMinutes' ? 'voice' : 'messages';
    const preferred = parsed.top ?? (view === 'channels' ? 'channels' : view === 'members' ? 'members' : null);
    const dimensions = joins ? [] : preferred ? [preferred] : ['members', 'channels'];
    // A ranking refused (plan, rights) doesn't take the rest of the report away.
    const [activity, ...rankings] = await Promise.all([
      fetchActivityAnalytics(query),
      ...dimensions.map((d) => fetchActivityRankings(query, rankBy, d, parsed.topN ?? (preferred ? 10 : 3)).catch(() => null)),
    ]);
    const data = required(activity);
    const k = data.kpis;
    const format = metric === 'voiceMinutes' ? minutes : num;
    if (metric === 'voiceMinutes' && !data.voiceAvailable) return empty(t('anx_top_unavailable'));

    const dates = data.series.map((d) => d.dateKey);
    const read = (d) => (metric === 'netJoins' ? (d.joined ?? 0) - (d.left ?? 0) : (d[metric] ?? 0));
    const values = data.series.map(read);
    const readPrevious = (d) =>
      ({ messages: d.prevMessages, voiceMinutes: d.prevVoiceMinutes, activeMembers: d.prevActiveMembers ?? 0, joined: d.prevJoined ?? 0, left: d.prevLeft ?? 0, netJoins: (d.prevJoined ?? 0) - (d.prevLeft ?? 0) })[metric];
    const summary = summarizeDays(data.series.map((d) => ({ date: d.dateKey, value: read(d) })));

    let headline;
    if (metric === 'joined' || metric === 'left') headline = fact(metricLabel(metric), k[metric]);
    else if (metric === 'netJoins') headline = { label: metricLabel(metric), value: num(k.netJoins.value), sub: t('anx_previous_period', { value: num(k.netJoins.previous) }) };
    else headline = compared(metricLabel(metric), k[metric].value, k[metric].previous, format);

    const facts = [];
    const insights = [];
    const refs = {};
    const cmp = metric === 'messages' || metric === 'voiceMinutes' || metric === 'activeMembers' ? k[metric] : null;
    if (cmp) insights.push(...trend(metricLabel(metric), cmp.value, cmp.previous));
    if (summary) {
      // A small average keeps its decimal: « 1.2 leaves a day » isn't « 1 ».
      const small = metric !== 'voiceMinutes' && Math.abs(summary.average) < 10;
      const average = fact(t('anx_ask_average'), small ? fmtNumber(Math.round(summary.average * 10) / 10) : format(summary.average), metricLabel(metric));
      // « A day »: the average is the answer, the total becomes a mark.
      if (parsed.perDay) {
        facts.push({ ...headline, label: t('anx_ask_total') });
        headline = average;
      } else facts.push(average);
      facts.push(
        fact(t('anx_ask_best_day'), format(summary.best.value), day(summary.best.date)),
        fact(t('anx_ask_low_day'), format(summary.low.value), day(summary.low.date)),
      );
      // The mean by weekday, not the sum: a period that ends within a week skews nothing.
      if (data.series.length >= 14) {
        const sums = Array.from({ length: 7 }, () => ({ total: 0, count: 0 }));
        for (const d of data.series) {
          const slot = sums[new Date(`${d.dateKey}T12:00:00`).getDay()];
          slot.total += read(d);
          slot.count++;
        }
        const names = [t('anx_rep_day_0'), t('anx_rep_day_1'), t('anx_rep_day_2'), t('anx_rep_day_3'), t('anx_rep_day_4'), t('anx_rep_day_5'), t('anx_rep_day_6')];
        const means = sums.map((s, i) => ({ name: names[i], value: s.count ? s.total / s.count : 0 })).sort((a, b) => b.value - a.value);
        facts.push(fact(t('anx_ask_best_weekday'), means[0].name, `${format(means[0].value)} · ${t('anx_ask_average').toLowerCase()}`));
        insights.push(t('anx_ins_weekday', { day: means[0].name, value: format(means[0].value) }));
      }
      for (const a of (data.anomalies ?? []).filter((a) => a.metric === metric).slice(-2)) {
        if (a.driver) refs[`#${a.driver.name ?? a.driver.channelId}`] = `<#${a.driver.channelId}>`;
        const driver = a.driver ? t('anx_ins_driver', { name: a.driver.name ?? a.driver.channelId, share: fmtNumber(Math.round(a.driver.share)) }) : '';
        insights.push(t(a.direction === 'up' ? 'anx_ins_peak' : 'anx_ins_dip', { day: day(a.dateKey), value: format(a.value), expected: format(a.expected), driver }));
        facts.push(fact(a.direction === 'up' ? t('anx_ask_unusual_up') : t('anx_ask_unusual_down'), format(a.value), `${day(a.dateKey)} · ${t('anx_ask_usual', { value: format(a.expected) })}`));
      }
    }

    const lists = rankings.filter((r) => r !== null && r.items.length > 0).map((ranking) => {
      const channels = ranking.dimension === 'channels';
      return list(
        channels ? t('anx_section_channels') : t('an_tab_members'),
        ranking.items.map((it) => (channels ? channel : member)(it.id, it.name, ranking.metric === 'voice' ? minutes(it.value) : num(it.value), t('anx_ask_share', { share: fmtNumber(Math.round((it.value / Math.max(1, ranking.total)) * 100)) }))),
      );
    });
    for (const ranking of rankings) {
      const top = ranking?.items.length && ranking.items.length >= 3 ? ranking.items[0] : null;
      const share = top ? Math.round((top.value / Math.max(1, ranking.total)) * 100) : 0;
      if (top && share >= 25) {
        const ofChannels = ranking.dimension === 'channels';
        const name = ofChannels ? `#${top.name ?? top.id}` : (top.name ?? t('an_member_fallback'));
        refs[name] = ofChannels ? `<#${top.id}>` : `<@${top.id}>`;
        insights.push(t('anx_ins_concentration', { name, share: fmtNumber(share) }));
      }
    }
    if (parsed.perDay && dates.length <= 31) {
      lists.unshift(list(t('anx_ask_by_day'), data.series.map((d) => item(d.dateKey, day(d.dateKey), format(read(d)))).reverse()));
    }
    const others = ['messages', 'voiceMinutes', 'activeMembers']
      .filter((key) => key !== metric && (key !== 'voiceMinutes' || data.voiceAvailable))
      .map((key) => item(key, metricLabel(key), (key === 'voiceMinutes' ? minutes : num)(k[key].value), versus(k[key].value, k[key].previous, key === 'voiceMinutes' ? minutes : num)));
    lists.push(list(t('anx_ask_other'), [...others, item('joined', t('anx_live_joins'), k.joined), item('left', t('anx_growth_left'), k.left)]));
    if (parsed.why) {
      // « Why »: what moved the most comes first, then the channels that slow down.
      const moved = ['messages', 'voiceMinutes', 'activeMembers']
        .filter((key) => data.voiceAvailable || key !== 'voiceMinutes')
        .map((key) => ({ key, delta: relativeDelta(k[key].value, k[key].previous) ?? 0 }))
        .sort((a, b) => Math.abs(b.delta) - Math.abs(a.delta));
      lists.unshift(list(t('anx_why_title'), moved.map(({ key }) => item(key, metricLabel(key), (key === 'voiceMinutes' ? minutes : num)(k[key].value), versus(k[key].value, k[key].previous, key === 'voiceMinutes' ? minutes : num)))));
      const health = await fetchChannelHealthReport(query).catch(() => null);
      const watch = (health?.channels ?? []).filter((r) => r.status === 'dead' || r.status === 'declining').sort((a, b) => a.score - b.score).slice(0, 5);
      if (watch.length) lists.splice(1, 0, list(t('anx_ask_to_watch'), watch.map((r) => channel(r.channelId, r.name, r.status === 'dead' ? t('anx_ch_dead') : t('anx_ch_declining'), `${num(r.messages)} ${t('anx_kpi_messages').toLowerCase()}`))));
    }

    return {
      headline,
      chart: dates.length > 1 ? { label: metricLabel(metric), dates, values, previous: parsed.compare ? data.series.map(readPrevious) : undefined, format } : undefined,
      insights: insights.slice(0, 4),
      refs,
      facts,
      // « Who talks the most »: the ranking comes before the detail day by day.
      lists: parsed.top ? [...lists].sort((a, b) => Number(b.title !== t('anx_ask_by_day')) - Number(a.title !== t('anx_ask_by_day'))) : lists,
    };
  }

  async function heatmapReport({ parsed, days, query }) {
    const key = parsed.metric === 'voiceMinutes' ? 'voice' : 'messages';
    const data = required(await fetchHeatmapComparison(query, days));
    const names = [t('anx_rep_day_0'), t('anx_rep_day_1'), t('anx_rep_day_2'), t('anx_rep_day_3'), t('anx_rep_day_4'), t('anx_rep_day_5'), t('anx_rep_day_6')];
    const fmt = (v) => (key === 'voice' ? minutes(v) : fmtNumber(Math.round(v * 10) / 10));
    const slots = names.flatMap((name, dow) => Array.from({ length: 24 }, (_, hour) => ({ id: `${dow}-${hour}`, label: `${name} ${hour} h`, value: data.current[dow]?.[hour]?.[key] ?? 0 })));
    const sorted = [...slots].sort((a, b) => b.value - a.value);
    if (!sorted[0]?.value) return empty(t('anx_ask_empty'));
    const byDay = names.map((name, dow) => ({ name, value: slots.slice(dow * 24, dow * 24 + 24).reduce((s, c) => s + c.value, 0) })).sort((a, b) => b.value - a.value);
    return {
      headline: fact(t('anx_ask_best_slot'), sorted[0].label, `${fmt(sorted[0].value)} · ${data.timezone}`),
      facts: [fact(t('anx_ask_best_weekday'), byDay[0].name), fact(t('anx_ask_low_weekday'), byDay.at(-1).name)],
      lists: [list(t('anx_ask_top_slots'), sorted.slice(0, 5).map((s) => item(s.id, s.label, fmt(s.value))))],
    };
  }

  async function contentReport({ view, query }) {
    const data = required(await fetchContentAnalytics(query));
    const sum = (source, ...keys) => keys.reduce((s, k) => s + (source[k] ?? 0), 0);
    const total = (label, ...keys) => compared(label, sum(data.totals, ...keys), sum(data.previous, ...keys));
    const share = (label, key) => fact(label, fmtPct((sum(data.totals, key) / Math.max(1, data.totals.messages ?? 0)) * 100), num(sum(data.totals, key)));
    const named = (rows) => rows.slice(0, 5).map((r) => item(r.key, r.name ?? r.key, r.count));

    if (view === 'emojis') {
      return {
        headline: total(t('anx_emojis_kpi_uses'), 'emojiUnicode', 'emojiGuild', 'emojiExternal'),
        facts: [total(t('anx_emojis_kpi_reactions'), 'reactUnicode', 'reactGuild', 'reactExternal')],
        lists: [list(t('anx_tab_emojis'), named(data.emojis)), list(t('anx_emojis_mode_reactions'), named(data.reactions))],
      };
    }
    if (view === 'stickers') {
      return { headline: total(t('anx_stickers_kpi_uses'), 'stickerGuild', 'stickerExternal', 'stickerStandard'), facts: [], lists: [list(t('anx_tab_stickers'), named(data.stickers))] };
    }
    if (view === 'gifs') {
      return {
        headline: total(t('anx_gif_kpi_count'), 'gifTenor', 'gifGiphy', 'gifUpload', 'gifOther'),
        facts: [],
        lists: [list(t('anx_gif_channels_title'), data.gifChannels.slice(0, 5).map((c) => channel(c.channelId, c.name, c.count)))],
      };
    }
    if (view === 'sites') {
      return { headline: total(t('anx_sites_kpi_messages'), 'withLink'), facts: [], lists: [list(t('anx_tab_sites'), data.domains.slice(0, 8).map((d) => item(d.domain, d.domain, d.count)))] };
    }
    return {
      headline: total(t('anx_kpi_messages'), 'messages'),
      facts: [share(t('anx_content_kpi_emoji'), 'withEmoji'), share(t('anx_content_kpi_reaction'), 'reactedMessages'), share(t('anx_content_kpi_link'), 'withLink'), share(t('anx_content_kpi_media'), 'withMedia'), share(t('anx_content_kpi_markdown'), 'withMarkdown')],
      lists: [list(t('anx_tab_emojis'), named(data.emojis))],
    };
  }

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
      lists: [list(t('anx_section_staff'), [...data.staff].sort((a, b) => b.closed - a.closed).slice(0, 5).map((s) => member(s.userId, s.name, s.closed, `${t('anx_staff_first_short')} : ${fmtDuration(s.firstResponseMedianSec)}`)))],
    };
  }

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

  async function networkReport({ query }) {
    const data = required(await fetchConversationNetwork(query));
    const all = data.totals;
    return {
      headline: fact(t('anx_net_links'), all.links),
      facts: [fact(t('anx_net_members'), all.members), fact(t('anx_net_reciprocity'), pctOrDash(all.reciprocity)), fact(t('anx_net_isolated'), all.isolatedCount)],
      lists: [list(t('anx_net_pairs'), data.pairs.slice(0, 5).map((p) => ({ ...item(`${p.a.userId}-${p.b.userId}`, `${p.a.name ?? t('an_member_fallback')} · ${p.b.name ?? t('an_member_fallback')}`, p.replies + p.mentions, t('anx_net_pair_counts', { replies: p.replies, mentions: p.mentions })), mention: `<@${p.a.userId}> · <@${p.b.userId}>` })))],
    };
  }

  const BUILDERS = {
    heatmap: heatmapReport,
    content: contentReport,
    emojis: contentReport,
    stickers: contentReport,
    gifs: contentReport,
    sites: contentReport,
    formatting: contentReport,
    moderation: moderationReport,
    'mod-advanced': moderationReport,
    staff: staffReport,
    performance: staffReport,
    tickets: staffReport,
    lifecycle: lifecycleReport,
    churn: lifecycleReport,
    interactions: networkReport,
    social: networkReport,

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

    responses: async ({ query }) => {
      const data = required(await fetchResponseTimes(query));
      return {
        headline: { label: t('anx_resp_median'), value: fmtDuration(data.total.medianSec), sub: t('anx_previous_period', { value: fmtDuration(data.previous.medianSec) }) },
        chart: data.daily.length > 1 ? { label: t('anx_resp_median'), dates: data.daily.map((d) => d.dateKey), values: data.daily.map((d) => d.medianSec ?? 0), format: fmtDuration } : undefined,
        facts: [fact(t('anx_resp_unanswered'), pctOrDash(data.total.unansweredRate)), compared(t('anx_resp_turns'), data.total.turns, data.previous.turns)],
        lists: [list(t('anx_section_channels'), data.channels.slice(0, 5).map((c) => channel(c.channelId, c.name, fmtDuration(c.medianSec), pctOrDash(c.unansweredRate))))],
      };
    },

    'channel-health': async ({ query }) => {
      const rows = required(await fetchChannelHealthReport(query)).channels;
      const labels = { dead: 'anx_ch_dead', declining: 'anx_ch_declining', saturated: 'anx_ch_saturated', quiet: 'anx_ch_quiet', healthy: 'anx_ch_healthy', growing: 'anx_ch_growing' };
      const watch = rows.filter((r) => r.status === 'dead' || r.status === 'declining' || r.status === 'saturated').sort((a, b) => a.score - b.score);
      return {
        headline: fact(t('anx_ask_to_watch'), watch.length),
        facts: Object.keys(labels).map((s) => fact(t(labels[s]), rows.filter((r) => r.status === s).length)),
        lists: [list(t('anx_ask_to_watch'), watch.slice(0, 6).map((r) => channel(r.channelId, r.name, t(labels[r.status]), `${num(r.messages)} ${t('anx_kpi_messages').toLowerCase()}`)))],
      };
    },

    concentration: async ({ parsed, query }) => {
      const data = required(await fetchConcentration(query, parsed.metric === 'voiceMinutes' ? 'voice' : 'messages'));
      const cur = data.current;
      if (!data.available || !cur) return empty(t('anx_top_unavailable'));
      const prev = data.previous;
      return {
        headline: { label: t('anx_conc_top10'), value: fmtPct(cur.top10Share), sub: prev ? t('anx_previous_period', { value: fmtPct(prev.top10Share) }) : undefined },
        facts: [fact(t('anx_conc_top1'), fmtPct(cur.top1Share)), fact(t('anx_conc_half'), cur.membersForHalf), fact(t('anx_conc_gini'), fmtNumber(Math.round(cur.gini * 100) / 100))],
        lists: [],
      };
    },

    words: async ({ query }) => {
      const data = required(await fetchRisingWords(query));
      if (!data.enabled) return empty(t('anx_words_disabled'));
      if (!data.hasData) return empty(t('anx_words_no_data'));
      const words = (rows) => rows.slice(0, 5).map((w) => item(w.word, w.word, w.count));
      return { facts: [], lists: [list(t('anx_words_rising'), words(data.rising)), list(t('anx_words_fresh'), words(data.fresh)), list(t('anx_words_falling'), words(data.falling))] };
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

    climate: async ({ query }) => {
      const data = required(await fetchClimateAnalytics(query));
      if (!data.enabled) return empty(t('aegis_climate_off_title'));
      return {
        headline: { label: t('aegis_metric_toxic_rate'), value: pctOrDash(data.current.toxicRate), sub: t('anx_previous_period', { value: pctOrDash(data.previous.toxicRate) }) },
        chart: data.daily.length > 1 ? { label: t('aegis_metric_toxic'), dates: data.daily.map((d) => d.dateKey), values: data.daily.map((d) => d.toxic), format: num } : undefined,
        facts: [compared(t('aegis_metric_analyzed'), data.current.analyzed, data.previous.analyzed), compared(t('aegis_metric_toxic'), data.current.toxic, data.previous.toxic)],
        lists: [list(t('aegis_channels_title'), data.channels.slice(0, 5).map((c) => channel(c.channelId, c.name, pctOrDash(c.toxicRate))))],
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

  /** Views without a recipe of their own (overview, messages, voice, live, comparison, channels…) are read on the activity. */
  async function buildReport(request) {
    const report = await (BUILDERS[request.view] ?? activityReport)(request);
    return { ...report, next: FOLLOW_UPS[request.view]?.filter((id) => id !== request.view) };
  }

  return { buildReport, format: { number: fmtNumber } };
}
