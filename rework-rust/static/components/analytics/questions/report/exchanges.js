// The reports on what is said and when: hours, content, network, answers, words, climate.
import { labeled } from 'kotbo/labeled';

/** Each view with its recipe; `kit`: what `figures.js` and `readings.js` give. */
export function exchangeReports(kit) {
  const {
    t, fmtNumber, fmtPct, fmtDuration, minutes, num, pctOrDash, fact, compared, list, item, channel, empty,
    required, fetchChannelHealthReport, fetchHeatmapComparison, fetchContentAnalytics,
    fetchConversationNetwork, fetchResponseTimes, fetchMentionImpact, fetchConcentration, fetchRisingWords, fetchClimateAnalytics,
  } = kit;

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

  async function networkReport({ query }) {
    const data = required(await fetchConversationNetwork(query));
    const all = data.totals;
    return {
      headline: fact(t('anx_net_links'), all.links),
      facts: [fact(t('anx_net_members'), all.members), fact(t('anx_net_reciprocity'), pctOrDash(all.reciprocity)), fact(t('anx_net_isolated'), all.isolatedCount)],
      lists: [list(t('anx_net_pairs'), data.pairs.slice(0, 5).map((p) => ({ ...item(`${p.a.userId}-${p.b.userId}`, `${p.a.name ?? t('an_member_fallback')} · ${p.b.name ?? t('an_member_fallback')}`, p.replies + p.mentions, t('anx_net_pair_counts', { replies: p.replies, mentions: p.mentions })), mention: `<@${p.a.userId}> · <@${p.b.userId}>` })))],
    };
  }

  /** What the hour after the mass mentions gives, against the hour before. */
  async function mentionReport({ query }) {
    const data = required(await fetchMentionImpact(query));
    const all = data.total;
    if (all.pings === 0) return empty(t('anx_mention_empty'));
    const one = (v) => (v === null ? '–' : fmtNumber(Math.round(v * 10) / 10));
    const change = (before, after) => `${one(before)} → ${one(after)}`;
    const kinds = { everyone: '@everyone', here: '@here', role: t('anx_mention_role') };
    return {
      headline: all.compared ? fact(t('anx_mention_leaves_after'), all.leavesAfter, t('anx_mention_leaves_before', { value: num(all.leavesBefore) })) : undefined,
      facts: [fact(t('anx_mention_count'), all.pings), fact(t('anx_mention_messages'), change(all.messagesBefore, all.messagesAfter), t('anx_mention_before_after')), fact(t('anx_mention_active'), change(all.activeBefore, all.activeAfter), t('anx_mention_before_after'))],
      lists: [list(t('anx_mention_leaves_by_kind'), data.byKind.filter((k) => k.compared).map((k) => item(k.kind, kinds[k.kind], change(k.leavesBefore, k.leavesAfter), labeled(t('anx_mention_count'), num(k.pings)))))],
    };
  }

  return {
    heatmap: heatmapReport,
    content: contentReport,
    emojis: contentReport,
    stickers: contentReport,
    gifs: contentReport,
    sites: contentReport,
    formatting: contentReport,
    interactions: networkReport,
    social: networkReport,

    responses: async (request) => {
      if (request.parsed.mentionImpact) return mentionReport(request);
      const { query } = request;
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
  };
}
