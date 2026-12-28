// The report on the activity: the messages, the voice, the arrivals and the departures.
import { relativeDelta } from './figures.js';
import { summarizeDays } from '../words.js';

/** `kit`: what `figures.js` and `readings.js` give. */
export function activityReportOf(kit) {
  const {
    t, fmtNumber, minutes, num, day, versus, trend, fact, compared, list, item, member, channel, empty,
    required, metricLabel, fetchActivityAnalytics, fetchActivityRankings, fetchChannelHealthReport,
  } = kit;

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

  return activityReport;
}
