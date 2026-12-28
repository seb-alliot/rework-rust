// The slides of a server.
import {
  dayMonth,
  emojiHtml,
  emotionLabel,
  faceHtml,
  html,
  monthName,
  number,
  told,
  trendLabel,
} from 'kotbo/wrapped-texts';
import { RELEASES } from 'kotbo/wrapped-stories';
import { TILTS, MEDALS, lead, sub, entering, actButton, hero, foot, fill, ring, stack, trophies, emojis, markdownRows } from './pieces.js';

// ---- A server's ----
const USES = {
  giveaways: ['wr_s_used_giveaways', 'wr_s_used_giveaways_sub'],
  site: ['wr_s_used_site', 'wr_s_used_site_sub'],
  shield: ['wr_s_used_shield', 'wr_s_used_shield_sub'],
  quests: ['wr_s_used_quests', 'wr_s_used_quests_sub'],
  tickets: ['wr_s_used_tickets', 'wr_s_used_tickets_sub'],
};
const COVERS = [['10.0', '#7c3aed', '#be123c'], ['10.1', '#0e7490', '#4f46e5'], ['10.2', '#9a3412', '#be185d']];

/** Second, first, third: each at its place on the steps. */
function podium(top) {
  const steps = [[top[1], 1, 56], [top[0], 0, 100], [top[2], 2, 40]].filter(([person]) => person);
  return html`<div class="podium">${steps.map(([person, place, height]) => html`<div class="pcol">
    ${faceHtml(person)}<b>${person.displayName ?? '—'}</b>
    <i data-style="height:${height}%;--k:${place}"><span aria-hidden="true">${MEDALS[place]}</span></i>
  </div>`)}</div>`;
}

export const SERVER = {
  intro: (d, { guild, guildName }) => html`
    ${guild?.iconUrl && html`<div class="r tw" data-style="--d:0;--w:30%"><img class="tilt round" data-style="--rot:8deg" src="${guild.iconUrl}" alt="" crossorigin="anonymous"></div>`}
    ${lead(told('wr_s_intro_lead', { guild: guildName }), 2)}
    ${hero(d.members, { d: 3 })}
    ${lead(told('wr_s_intro_after'), 4)}`,

  activity: (d) => html`
    ${lead(told('wr_s_act_lead'))}
    ${hero(d.messages, { mode: 'm' })}
    ${lead(told('wr_s_act_after', { hours: number(Math.round(d.voiceHours)) }), 2)}
    ${fill([{ label: told('wr_s_act_joined'), value: d.joined, text: `+${number(d.joined)}` }, { label: told('wr_s_act_left'), value: d.left, text: `−${number(d.left)}` }], 3)}
    ${d.peakMembers && foot([[d.peakMembers.count, told('wr_s_act_peak', { date: dayMonth(d.peakMembers.date) })]], 4)}`,

  recordDay: (d) => html`
    ${lead(told('wr_s_rec_lead', { date: dayMonth(d.date) }))}
    ${hero(d.messages)}
    ${lead(told('wr_s_rec_after'), 2)}`,

  podium: (d) => html`
    ${lead(told('wr_s_pod_lead'))}
    ${entering(1, podium(d.top))}
    ${foot(d.channels.slice(0, 2).map((channel) => [`#${channel.name}`, `${number(channel.messages)} ${told('wr_tile_messages').toLowerCase()}`]), 3)}`,

  highlights: (d) => html`
    ${lead(told('wr_s_hi_lead'))}
    ${stack([
      d.raid && { big: number(d.raid.refused), title: told('wr_s_hi_raid'), sub: told('wr_s_hi_raid_sub', { date: dayMonth(d.raid.date) }) },
      d.giveaway && { big: number(d.giveaway.participants), title: told('wr_s_hi_giveaway'), sub: told('wr_s_hi_giveaway_sub') },
      d.reactedMessage && { big: number(d.reactedMessage.reactions), title: told('wr_s_hi_react'), sub: told('wr_s_hi_react_sub') },
    ].filter(Boolean))}`,

  eventsGiveaways: (d) => html`
    ${lead(told('wr_s_ev_lead'))}
    ${hero(d.events, { unit: told('wr_s_ev_unit'), mode: 'm' })}
    ${d.topEvents.length > 0 && fill(d.topEvents.slice(0, 3).map((event) => ({ label: event.title, value: event.participants, text: told('wr_s_ev_people', { n: number(event.participants) }) })), 2)}
    ${foot([[d.eventParticipations, told('wr_s_ev_parts')], [d.giveaways, told('wr_s_ev_giveaways')], [d.winners, told('wr_s_ev_winners')]], 4)}`,

  rpg: (d) => html`
    ${lead(told('wr_s_rpg_lead'))}
    ${hero(d.adventurers, { unit: told('wr_s_rpg_unit'), mode: 'm' })}
    ${foot([[d.battles, told('wr_s_rpg_battles')], [d.dungeons, told('wr_s_rpg_dungeons')], ...(d.topGuild ? [[d.topGuild, told('wr_s_rpg_guild')]] : [])], 3)}`,

  reactions: (d, { guildName }) => {
    const top = Math.max(...d.monthly, 0);
    const best = d.monthly.indexOf(top);
    return html`
      ${lead(told('wr_s_re_lead', { guild: guildName }))}
      ${d.top[0] && hero(d.top[0].count, { unit: told('wr_s_re_unit'), mode: 'm' })}
      ${fill(d.top.map((one) => ({ label: one.emoji, value: one.count })), 2)}
      ${d.monthly.length > 0 && entering(4, html`
        <div class="mbars" role="img" aria-label="${told('wr_s_re_peak')}">${d.monthly.map((value, month) => html`<i class="${month === best ? 'pk' : ''}" data-style="--h:${top ? value / top : 0};--k:${month}"></i>`)}</div>
        <div class="max"><span>${monthName(0, 'short')}</span><span>${told('wr_s_re_peak')}</span><span>${monthName(11, 'short')}</span></div>`)}
      ${foot([[d.total, told('wr_s_re_total')], [d.mentions, told('wr_s_re_mentions')]], 5)}`;
  },

  markdown: (d) => html`
    ${emojis(d.topEmojis.slice(0, 4), 0)}
    ${lead(told('wr_s_md_lead'), 1)}
    ${hero(d.percent, { unit: told('wr_m_md_unit'), d: 2 })}
    ${lead(told('wr_s_md_after'), 3)}
    ${fill(markdownRows(d.breakdown, ['bold', 'code', 'quote', 'spoiler']), 4)}`,

  climate: (d) => html`
    ${lead(told('wr_s_cl_lead'))}
    ${entering(1, html`<div class="duo">
      ${d.pulseAverage !== null && ring(d.pulseAverage / 100, Math.round(d.pulseAverage), told('wr_s_cl_label'))}
      ${d.trend && html`<div>${lead(told('wr_s_cl_trend'))}<div class="hero w wr-trend">${trendLabel(d.trend)}</div></div>`}
    </div>`)}
    ${d.emotions?.length > 0 && fill(d.emotions.map((emotion) => ({ label: emotionLabel(emotion.key), value: emotion.percent, text: `${Math.round(emotion.percent)} %` })), 3)}`,

  roles: (d) => html`
    ${lead(told('wr_s_ro_lead', { role: d.top[0]?.name ?? '' }))}
    ${d.top[0] && hero(d.top[0].count, { unit: told('wr_s_ro_unit'), mode: 'm' })}
    ${fill(d.top.map((role) => ({ label: role.name, value: role.count, color: role.color })), 2)}`,

  trophiesTalk: (d) => html`
    ${lead(told('wr_s_tr_talk_lead'))}
    ${trophies(d.items)}`,

  trophiesShare: (d) => html`
    ${lead(told('wr_s_tr_share_lead'))}
    ${trophies(d.items)}`,

  unusedAssets: ({ emojis: { never, sample, lonely }, stickers }, { guildName }) => {
    // Each used only once in the year.
    const alone = [[lonely, 'wr_s_un_lonely_emoji'], [stickers.lonely, 'wr_s_un_lonely_sticker']].filter(([one]) => one);
    return html`
      <div class="coll r" data-style="--d:0">${sample.slice(0, 4).map(({ id }, i) => html`<span data-style="--rot:${TILTS[i % 4]}deg"><span class="ce" aria-hidden="true">${emojiHtml(id)}</span></span>`)}</div>
      ${lead(told('wr_s_un_lead', { guild: guildName }), 1)}
      ${hero(never + stickers.never, { unit: told('wr_s_un_unit'), d: 2, mode: 'm' })}
      ${lead(told('wr_s_un_after'), 3)}
      ${alone.length > 0 && stack(alone.map(([{ name }, said]) => ({ big: '1', title: name, sub: told(said) })), 4)}`;
  },

  staffSummary: (d) => html`
    ${lead(told('wr_s_st_lead'))}
    ${hero(d.ticketsResolved)}
    ${lead(d.firstResponseMedianMinutes !== null ? told('wr_s_st_after', { n: Math.round(d.firstResponseMedianMinutes) }) : told('wr_s_st_after_nomedian'), 2)}
    ${foot([[d.staffCount, told('wr_s_st_members')], [d.poles, told('wr_s_st_poles')]], 4)}`,

  kotboMoved: () => html`
    ${lead(told('wr_s_moved_lead'))}
    ${hero(RELEASES.length, { unit: told('wr_s_moved_unit') })}
    <div class="fan r" data-style="--d:2" aria-hidden="true">${COVERS.map(([version, from, to], i) => html`<span data-style="--i:${i};--c1:${from};--c2:${to}">v${version}</span>`)}</div>
    ${lead(told('wr_s_moved_after'), 3)}`,

  kotboUsed: (d, { guildName }) => html`
    ${lead(told('wr_s_used_lead', { guild: guildName }))}
    ${stack(d.items.map((item) => ({ big: number(item.count), title: told(USES[item.key]?.[0]), sub: told(USES[item.key]?.[1]) })))}
    ${entering(5, actButton('trailer', told('wr_s_used_trailer')))}`,

  end: (_, { guildName }) => html`
    ${lead(told('wr_s_end_lead'))}
    ${hero(told('wr_s_end_hero', { guild: guildName }), { mode: 'w' })}
    ${sub(told('wr_s_end_sub'), 2)}
    ${entering(3, actButton('recap', told('wr_recap_view_server')))}`,
};
