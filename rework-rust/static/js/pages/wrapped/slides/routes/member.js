// The slides of a member.
import { archetypeArt } from 'kotbo/wrapped-art';
import {
  archetypeLabel,
  archetypePhrase,
  dayMonth,
  emojiHtml,
  html,
  nightShare,
  number,
  told,
  weekdayName,
} from 'kotbo/wrapped-texts';
import { YEAR } from 'kotbo/wrapped-stories';
import { DAYS_BEFORE, lead, sub, kick, entering, actButton, hero, foot, fill, rank, emojis, markdownRows } from './pieces.js';

// ---- A member's: `say` speaks to them, or of them to someone else ----
export const MEMBER = {
  intro: (d, { guildName, subject, name, isPublic }) => html`
    ${subject?.avatarUrl && html`<div class="r tw" data-style="--d:0;--w:46%"><img class="tilt round" data-style="--rot:-7deg" src="${subject.avatarUrl}" alt="" crossorigin="anonymous"></div>`}
    ${lead(isPublic ? told('wr_m_intro_public', { guild: guildName }) : told('wr_m_intro_hello', { name, guild: guildName }), 1)}
    ${hero(String(YEAR), { d: 2 })}
    ${isPublic ? name && lead(name, 3) : lead(told('wr_m_intro_private'), 3)}
    ${d.joinedAt && html`<span class="wr-sr">${dayMonth(d.joinedAt)}</span>`}`,

  messages: (d, { whoMid, say }) => html`
    ${lead(say('wr_m_messages_lead', { who: whoMid }))}
    ${hero(d.total)}
    ${lead(told('wr_m_messages_unit'), 2)}
    ${foot([[told('wr_m_messages_top_n', { n: d.topPercent }), told('wr_m_messages_top')], [told('wr_m_messages_rank', { rank: d.rank }), told('wr_m_messages_rank_of', { of: number(d.ofMembers) })]], 4)}`,

  voice: (d, { whoMid, say }) => {
    const days = Math.floor(d.hours / 24);
    return html`
      ${lead(say('wr_m_voice_lead', { who: whoMid }))}
      ${hero(Math.round(d.hours), { unit: told('wr_m_voice_unit') })}
      ${lead(html`${told('wr_m_voice_after')}${days >= 1 && html` <b>${told('wr_m_voice_days', { n: days })}</b>`}`, 2)}
      ${d.topChannel && foot([[`${Math.round(d.topChannel.hours)} h`, say('wr_m_voice_top', { channel: d.topChannel.name })]], 4)}`;
  },

  streak: (d, { say }) => html`
    ${lead(say('wr_m_streak_lead'))}
    ${hero(d.longestDays, { unit: told('wr_m_streak_unit') })}
    ${lead(told('wr_m_streak_after', { from: dayMonth(d.from), to: dayMonth(d.to) }), 2)}
    ${entering(3, html`<div class="well"><div class="cal" role="img" aria-label="${told('wr_m_streak_cal', { n: d.activeDays })}">
      ${Array.from({ length: DAYS_BEFORE }, () => html`<i class="e"></i>`)}
      ${d.calendar.map((day, i) => html`<i class="${day === 2 ? 's' : day ? 'a' : ''}" data-style="--k:${i}"></i>`)}
    </div></div>`)}
    ${foot([[d.activeDays, told('wr_m_streak_active')]], 4)}`,

  peak: (d, { say }) => {
    const top = Math.max(...d.hourly, 1);
    const kindOf = (hour) => (hour === d.peakHour ? 'm' : hour >= 23 || hour < 4 ? 'n' : '');
    return html`
      ${lead(say('wr_m_peak_lead'))}
      ${hero(d.peakHour, { unit: ' h' })}
      ${entering(2, html`<div class="well">
        <div class="hist" role="img" aria-label="${d.peakHour} h">${d.hourly.map((value, hour) => html`<i class="${kindOf(hour)}" data-style="height:${(value / top) * 100}%;--k:${hour}"></i>`)}</div>
        <div class="hax"><span>0 h</span><span>6 h</span><span>12 h</span><span>18 h</span><span>23 h</span></div>
      </div>`)}
      ${foot([[`${d.nightPercent || nightShare(d.hourly)} %`, say('wr_m_peak_night')], [weekdayName(d.strongestWeekday), say('wr_m_peak_day', { pct: d.weekdayPercent })]], 3)}`;
  },

  favoriteChannel: (d, { whoMid, say }) => {
    const question = say('wr_m_quiz_lead', { who: whoMid });
    return html`
      ${lead(question)}
      ${sub(told('wr_m_quiz_sub'), 1)}
      <div class="opts r" data-style="--d:2" role="group" aria-label="${question}">
        ${d.options.map((option) => html`<button type="button" class="opt" data-picks="${option.channelId}"><span>#${option.name}</span></button>`)}
      </div>
      <div class="wr-answer" aria-live="polite" data-answer></div>`;
  },

  markdown: (d, { say }) => html`
    ${hero(d.percent, { unit: told('wr_m_md_unit'), d: 0 })}
    ${lead(say('wr_m_md_lead'), 1)}
    ${fill(markdownRows(d.breakdown, ['bold', 'code', 'quote', 'spoiler', 'heading']), 2)}`,

  emojis: (d, { since, say }) => {
    // Counted since a day of the year only: the slide says which.
    const from = since?.reactionsReceived > `${YEAR}-01-01` ? since.reactionsReceived : null;
    const received = from ? told('wr_m_emoji_received_since', { date: dayMonth(from) }) : told('wr_m_emoji_received');
    return html`
      ${d.signature && html`<span class="bigemo r" data-style="--d:0;--rot:-10deg" aria-hidden="true">${emojiHtml(d.signature.emoji)}</span>`}
      ${lead(say('wr_m_emoji_lead'), 1)}
      ${d.signature && hero(d.signature.count, { unit: told('wr_m_emoji_unit'), d: 2, mode: 'm' })}
      ${emojis(d.top, 3)}
      ${foot([[d.reactionsGiven, told('wr_m_emoji_given')], ...(d.reactionsReceived !== null ? [[d.reactionsReceived, received]] : [])], 5)}`;
  },

  accomplices: (d) => html`
    ${lead(told('wr_m_acc_lead'))}
    ${rank(d.top.map((person) => ({ person, value: number(person.exchanges) })), 1)}
    ${lead(told('wr_m_acc_after'), 4)}
    ${foot([[d.mentionsGiven, told('wr_m_acc_given')], [d.mentionsReceived, told('wr_m_acc_received')]], 5)}`,

  levels: (d, { who, say }) => html`
    ${lead(say('wr_m_lvl_lead', { who }))}
    ${hero(`+${d.toLevel - d.fromLevel}`, { unit: told('wr_m_lvl_unit') })}
    ${lead(told('wr_m_lvl_range', { from: d.fromLevel, to: d.toLevel }), 2)}
    ${foot([[d.xpGained, told('wr_m_lvl_xp')], [d.coinsGained, told('wr_m_lvl_coins')]], 4)}`,

  roles: (d, { who, say }) => html`
    ${lead(say('wr_m_roles_lead', { who }))}
    ${hero(d.total, { unit: told('wr_m_roles_unit') })}
    ${d.gained.length > 0 && html`
      ${lead(told('wr_m_roles_gained', { n: d.gained.length }), 2)}
      <div class="rolec r" data-style="--d:3">${d.gained.map((role) => html`<span><i data-style="--c:${role.color}"></i>${role.name} <small>${dayMonth(role.date)}</small></span>`)}</div>`}`,

  eventsGiveaways: (d, { whoMid, say }) => html`
    ${lead(say('wr_m_ev_lead', { who: whoMid }))}
    ${hero(d.events, { unit: told('wr_m_ev_unit'), mode: 'm' })}
    ${foot([[d.giveawaysEntered, told('wr_m_ev_giveaways', { won: d.giveawaysWon })], [d.giveawaysOfYear, told('wr_m_ev_of_year')]], 3)}`,

  rpg: (d, { whoMid, say }) => html`
    ${lead(say('wr_m_rpg_lead', { who: whoMid }))}
    ${hero(d.level)}
    ${foot([[d.battles, told('wr_m_rpg_battles')], [d.dungeons, told('wr_m_rpg_dungeons')], [d.fish, told('wr_m_rpg_fish')]], 3)}`,

  staff: (d) => {
    const last = d.promotions.at(-1);
    return html`
      ${kick(told('wr_m_staff_kick'))}
      ${lead(told('wr_m_staff_lead'), 1)}
      ${hero(d.ticketsHandled, { unit: told('wr_m_staff_unit'), d: 2 })}
      ${last && lead(told('wr_m_staff_promo', { grade: last.toGrade, date: dayMonth(last.date) }), 3)}
      ${foot([[d.promotions.length, told('wr_m_staff_promotions')], [d.absences.count, told('wr_m_staff_absences', { days: d.absences.days })]], 4)}`;
  },

  personality: ({ archetype }, { whoMid, say, isPublic }) => {
    const night = archetype.id === 'night_owl' && archetype.evidence.nightPercent;
    return html`
      ${lead(say('wr_m_pers_lead', { who: whoMid }))}
      <div class="r tw" data-style="--d:4;--w:100%"><img class="tilt" data-style="--rot:-3deg" src="${archetypeArt(archetype.id)}" alt="${archetypeLabel(archetype.id)}"></div>
      ${hero(archetypeLabel(archetype.id), { d: 7, mode: 'w' })}
      ${sub([night ? `${say('wr_arch_night_percent', { n: night })} ` : '', archetypePhrase(archetype.id, isPublic)], 9)}`;
  },

  end: (_, { guildName }) => html`
    ${lead(told('wr_m_end_lead', { guild: guildName }))}
    ${hero(told('wr_m_end_hero'), { mode: 'w' })}
    ${entering(2, actButton('recap', told('wr_recap_view')))}`,
};
