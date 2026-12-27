// The slides of a Wrapped: a member's, a server's, the ones of a server too
// small for one, those of all the member's servers, the staff's, and the trailer
// of Kotbo's year. A slide enters piece by
// piece, in the order of its `--d`.
import { archetypeArt } from 'kotbo/wrapped-art';
import { archetypeLabel, archetypePhrase, compact, dayMonth, emojiHtml, emotionLabel, faceHtml, html, isCalm, minutesLabel, monthName, nightShare, number, putHtml, told, trendLabel, weekdayName } from 'kotbo/wrapped-texts';
import { RELEASES, YEAR } from 'kotbo/wrapped-stories';

const TILTS = [-8, 6, -4, 9];
const CARD_TILTS = [-2.5, 2, -1.5, 1.5];
const MEDALS = ['🥇', '🥈', '🥉'];
/** The empty days before January 1st: the calendar's weeks start on Monday. */
const DAYS_BEFORE = (new Date(Date.UTC(YEAR, 0, 1)).getUTCDay() + 6) % 7;
const LEAST = { members: 30, messages: 5000 };

// ---- What slides are made of ----
const lead = (words, d = 0) => html`<p class="lead r" data-style="--d:${d}">${words}</p>`;
const sub = (words, d) => html`<p class="sub r" data-style="--d:${d}">${words}</p>`;
const kick = (words) => html`<p class="kick r">${words}</p>`;
const entering = (d, content) => html`<div class="r" data-style="--d:${d}">${content}</div>`;
const actButton = (action, label, variant = 'primary') => html`<button type="button" class="btn btn-${variant} btn-md" data-act="${action}">${label}</button>`;

/** The giant number or words of a slide. A number counts up. */
function hero(value, { unit = '', d = 1, mode = '' } = {}) {
  const isNumber = typeof value === 'number';
  const text = isNumber ? compact(value) : value;
  const length = text.length + (unit ? unit.length * 0.3 + 0.5 : 0);
  const shown = isNumber ? html`<span aria-label="${text}"><span aria-hidden="true" data-counts-to="${value}">${isCalm() ? text : 0}</span></span>` : value;
  return html`<div class="hero r ${mode}" data-style="--d:${d};--n:${length}"><span class="nu">${shown}${unit && html`<span class="u">${unit}</span>`}</span></div>`;
}

/** The details at the bottom: the value in bold, what it counts under it. */
const foot = (items, d) => html`<div class="foot r" data-style="--d:${d}">${items.map(([value, label]) => html`<span><b>${typeof value === 'number' ? number(value) : value}</b>${label}</span>`)}</div>`;

/** Bars that fill up, the greatest value taking the whole track. */
function fill(rows, d) {
  const top = Math.max(...rows.map((row) => row.value), 0);
  return html`<div class="fill r" data-style="--d:${d}">${rows.map((row, i) => html`<div>
    <div class="fl"><span>${row.color && html`<i class="dot" data-style="--c:${row.color}"></i>`}${emojiHtml(row.label)}</span><b>${row.text ?? number(row.value)}</b></div>
    <div class="tr ${!row.color && i % 2 ? 'alt' : ''}"><i data-style="--w:${top > 0 ? Math.max(0, row.value / top) : 0};--k:${i}${row.color ? `;--c:${row.color}` : ''}"></i></div>
  </div>`)}</div>`;
}

/** `rows`: a `person`, its `value`, and what is told `under` its name. */
const rank = (rows, d) => html`<ol class="rank">${rows.map(({ person, value, under }, i) => html`<li class="r" data-style="--d:${d + i}">
  <span class="ix">${i + 1}</span>${faceHtml(person)}<span class="nm">${person.displayName ?? '—'}${under && html`<small>${under}</small>`}</span><b>${value}</b>
</li>`)}</ol>`;

const ring = (part, value, label) => html`<div class="wr-ring" data-style="--p:${Math.max(0, Math.min(1, part))};--len:289">
  <svg viewBox="0 0 110 110" aria-hidden="true"><circle class="bgc" cx="55" cy="55" r="46"/><circle class="fgc" cx="55" cy="55" r="46"/></svg>
  <div><b>${value}</b><span>${label}</span></div>
</div>`;

const stack = (cards, d = 1) => html`<div class="stack">${cards.map((card, i) => entering(d + i, html`<div class="cd" data-style="--rot:${CARD_TILTS[i % 4]}deg"><b>${card.big}</b><span>${card.title}</span><small>${card.sub}</small></div>`))}</div>`;

/** The members who did the most of something, a card by thing. */
const TROPHIES = { roleChanges: 'wr_s_tr_role_changes', mostRoles: 'wr_s_tr_most_roles' };
const trophies = (items) => stack(items.map(({ key, person, count: times }) => ({
  big: number(times), title: person.displayName ?? '—', sub: told(TROPHIES[key] ?? `wr_s_tr_${key}`) ?? '',
})));

const emojis = (list, d) => html`<div class="coll r" data-style="--d:${d}">${list.map((one, i) => html`<span data-style="--rot:${TILTS[i % 4]}deg"><span class="ce" aria-hidden="true">${emojiHtml(one.emoji)}</span><b>${number(one.count)}</b></span>`)}</div>`;

const markdownRows = (breakdown, names) => names.map((name) => ({ label: told({ bold: 'wr_m_md_bold', code: 'wr_m_md_code', quote: 'wr_m_md_quote', spoiler: 'wr_m_md_spoiler', heading: 'wr_m_md_heading' }[name]), value: breakdown[name] }));

// ---- A member's: `say` speaks to them, or of them to someone else ----
const MEMBER = {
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

const SERVER = {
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

// ---- All the servers of the member ----
const GLOBAL = {
  servers: (d) => html`
    ${lead(told('wr_g_servers_lead'))}
    ${hero(d.count, { unit: told('wr_g_servers_unit') })}
    ${fill(d.guilds.slice(0, 5).map((guild) => ({ label: guild.name, value: guild.messages })), 2)}`,

  totals: (d) => html`
    ${lead(told('wr_g_totals_lead'))}
    ${stack([
      { big: number(d.messages), title: told('wr_g_totals_messages') },
      { big: `${number(Math.round(d.voiceHours))} h`, title: told('wr_g_totals_voice') },
      { big: number(d.activeDays), title: told('wr_g_totals_days') },
      { big: number(d.reactionsGiven), title: told('wr_g_totals_reactions') },
    ])}`,

  topServer: (d) => html`
    ${lead(told('wr_g_top_lead'))}
    ${hero(d.name, { mode: 'w' })}
    ${lead(told('wr_g_top_after', { n: number(d.messages), pct: d.percent }), 3)}`,

  personality: ({ archetype }) => html`
    ${lead(told('wr_g_pers_lead'))}
    <div class="r tw" data-style="--d:1;--w:100%"><img class="tilt" data-style="--rot:3deg" src="${archetypeArt(archetype.id)}" alt="${archetypeLabel(archetype.id)}"></div>
    ${hero(archetypeLabel(archetype.id), { d: 2, mode: 'w' })}
    ${sub(archetypePhrase(archetype.id, false), 3)}`,
};

// ---- The staff's: the team, then the sheet of who looks ----
const sheetRow = (label, value, under) => html`<div class="list-row">
  <span class="list-row__text"><span class="list-row__label">${label}</span>${under && html`<span class="list-row__description">${under}</span>`}</span>
  <span>${value}</span>
</div>`;
const counted = (value, one, several) => html`<span><b>${value}</b>${told(value === 1 ? one : several)}</span>`;

const STAFF = {
  teamReport: (d) => html`
    ${kick(told('wr_t_kick'))}
    ${lead(told('wr_t_team_lead'), 1)}
    ${hero(d.ticketsResolved, { d: 2 })}
    ${lead(told('wr_t_team_after'), 3)}
    ${foot([[d.sanctions, told('wr_t_team_sanctions')], [d.staffCount, told('wr_t_team_staff')], [d.poles, told('wr_t_team_poles')]], 4)}`,

  firstResponse: (d) => {
    const months = d.months.map((value) => value ?? 0);
    const top = Math.max(...months, 0) || 1;
    const gained = (d.previousYearMedianMinutes ?? 0) - d.medianMinutes;
    return html`
      ${lead(told('wr_t_fr_lead'))}
      ${hero(Math.round(d.medianMinutes), { unit: told('wr_t_fr_unit') })}
      ${gained > 0 && lead(told('wr_t_fr_better', { n: Math.round(gained) }), 2)}
      ${entering(3, html`<div class="well">
        <div class="hist" data-style="height:calc(22 * var(--u))" role="img" aria-label="${told('wr_t_fr_lead')}">${months.map((value, month) => html`<i class="${month === months.length - 1 ? 'm' : ''}" data-style="height:${(value / top) * 100}%;--k:${month}"></i>`)}</div>
        <div class="hax"><span>${told('wr_t_fr_axis_start')}</span><span>${told('wr_t_fr_axis_end')}</span></div>
      </div>`)}`;
  },

  promotions: (d) => html`
    ${lead(told('wr_t_pro_lead', { n: d.items.length }))}
    ${rank(d.items.slice(0, 5).map((person) => ({ person, under: person.grade, value: dayMonth(person.date) })), 1)}`,

  absences: (d) => html`
    ${lead(told('wr_t_abs_lead'))}
    ${hero(d.count)}
    ${lead(told('wr_t_abs_after', { pct: Math.round(d.plannedPercent) }), 2)}
    ${foot([[d.days, told('wr_t_abs_days')]], 3)}`,

  arrivals: (d) => html`
    ${lead(`${told('wr_t_arr_lead')} ${d.people.map((person) => person.displayName).filter(Boolean).join(', ')}`)}
    ${hero(d.people.length, { unit: told('wr_t_arr_unit') })}
    <div class="coll r" data-style="--d:2">${d.people.slice(0, 6).map((person, i) => html`<span data-style="--rot:${TILTS[i % 4]}deg">${faceHtml(person)}<b>${person.displayName ?? '—'}</b></span>`)}</div>
    ${foot([[d.tutoringsDone, told('wr_t_arr_tutorings')], [d.missionsDone, told('wr_t_arr_missions')]], 3)}`,

  meetingsTasks: (d) => html`
    ${lead(told('wr_t_mt_lead'))}
    ${hero(d.tasksDone)}
    ${entering(2, html`<div class="duo">
      ${d.attendancePercent !== null && ring(d.attendancePercent / 100, `${Math.round(d.attendancePercent)} %`, told('wr_t_mt_attendance'))}
      <div class="foot bare">${counted(d.meetings, 'wr_t_mt_meetings_one', 'wr_t_mt_meetings')}${counted(d.tasksOpen, 'wr_t_mt_open_one', 'wr_t_mt_open')}</div>
    </div>`)}`,

  mvp: (d) => html`
    ${d.person.avatarUrl && html`<div class="r tw" data-style="--d:0;--w:50%"><img class="tilt round" data-style="--rot:-6deg" src="${d.person.avatarUrl}" alt="" crossorigin="anonymous"></div>`}
    ${lead(told('wr_t_mvp_lead'), 1)}
    ${hero(d.person.displayName ?? '—', { d: 2, mode: 'w' })}
    ${foot([[d.tickets, told('wr_t_mvp_tickets')], ...(d.firstResponseMedianMinutes !== null ? [[`${Math.round(d.firstResponseMedianMinutes)} min`, told('wr_t_mvp_response')]] : [])], 3)}`,

  sheet: (d) => html`
    ${kick(told('wr_t_sheet_kick'))}
    ${lead(told('wr_t_sheet_lead', { name: d.person.displayName ?? '' }), 1)}
    ${entering(2, html`<div class="section-card section-card--flush">
      ${sheetRow(told('wr_t_sheet_tickets'), d.ticketsHandled)}
      ${sheetRow(told('wr_t_sheet_response'), d.firstResponseMedianMinutes !== null ? minutesLabel(d.firstResponseMedianMinutes) : '—')}
      ${sheetRow(told('wr_t_sheet_sanctions'), d.sanctions)}
      ${sheetRow(told('wr_t_sheet_promotion'), d.promotion ? dayMonth(d.promotion.date) : told('wr_t_sheet_none'), d.promotion?.toGrade)}
      ${sheetRow(told('wr_t_sheet_absences'), d.absences.count, told('wr_t_sheet_days', { n: d.absences.days }))}
    </div>`)}
    ${entering(3, actButton('recap', told('wr_recap_view')))}`,
};

// ---- Kotbo's year: what its devices show is drawn, not captured ----
const headed = (kicker, title, words) => html`${kick(told(kicker))}${hero(told(title), { mode: 'w' })}${lead(told(words), 2)}`;
const device = (kind, tilt, content, where = '') => html`<div class="r devw ${where}" data-style="--d:3"><div class="dev ${kind}" data-style="${tilt ? `--rot:${tilt}deg` : ''}">${content}</div></div>`;
const phone = (tilt, content, where) => device('phone', tilt, html`<div class="scr"><div class="mk">${content}</div></div>`, where);
const switched = (name) => html`<div class="mk-row"><span>${name}</span><i class="mk-sw on"></i></div>`;

const TRAILER = {
  hook: () => html`
    ${hero(told('wr_k_hook_1'), { mode: 'w' })}
    ${hero(RELEASES.length, { unit: told('wr_k_hook_2'), d: 2 })}
    ${hero(told('wr_k_hook_3'), { d: 3, mode: 'w' })}
    <img class="fiche r" data-style="--d:4" src="/wrapped-releases/10.1.webp" alt="Kotbo 10.1" width="1230" height="1100">`,

  shield: () => html`
    ${headed('wr_k_shield_kick', 'wr_k_shield_hero', 'wr_k_shield_lead')}
    ${phone(-6, html`<p class="mk-k">Anti-raid</p><p class="mk-t">${told('wr_k_mk_alert')}</p>
      <div class="mk-seg"><span>Normal</span><span>Vigilance</span><span class="on">Raid</span></div>
      ${['Shield', 'Kotbo Vision', 'Captcha'].map(switched)}<p class="mk-cmd">/shield</p>`, 'e')}`,

  site: (_, { guild }) => html`
    ${headed('wr_k_site_kick', 'wr_k_site_hero', 'wr_k_site_lead')}
    ${phone(5, html`<p class="mk-t">${guild?.name ?? 'Kotbo'}</p>
      <div class="mk-blk"><b>${told('wr_k_mk_rules')}</b><b>${told('wr_k_mk_events')}</b><b>${told('wr_k_mk_join')}</b></div><div class="mk-drag">+</div>`)}`,

  ident: (_, { guild }) => html`
    ${headed('wr_k_ident_kick', 'wr_k_ident_hero', 'wr_k_ident_lead')}
    <div class="ba r" data-style="--d:3">
      <div><span class="ba-l">${told('wr_k_before')}</span><div class="ba-row"><span class="pic">K</span><b>Kotbo</b><i>APP</i></div></div>
      <div><span class="ba-l">${told('wr_k_after')}</span><div class="ba-row on"><span class="pic">${(guild?.name ?? 'N').slice(0, 1)}</span><b>${guild?.name ?? 'Bot'}</b><i>APP</i></div></div>
    </div>`,

  tickets: () => html`
    ${headed('wr_k_tickets_kick', 'wr_k_tickets_hero', 'wr_k_tickets_lead')}
    ${phone(-5, html`<p class="mk-k">kotbo.fr</p><p class="mk-t">${told('wr_k_mk_ticket')}</p><div class="mk-field">E-mail<span>${told('wr_k_mk_email')}</span></div><span class="mk-btn">OK</span>`, 'e sm')}`,

  dash: () => html`
    ${headed('wr_k_dash_kick', 'wr_k_dash_hero', 'wr_k_dash_lead')}
    ${device('laptop', 0, html`<div class="scr" role="img" aria-label="${told('wr_k_alt_accueil')}">
      <div class="dash"><i></i><div><b>Tickets</b><b>${told('wr_k_mk_sanctions')}</b><b>${told('wr_k_mk_absences')}</b><b>${told('wr_k_mk_meetings')}</b></div></div>
    </div>`, 'wide')}`,

  tournaments: (_, { guild }) => html`
    ${headed('wr_k_tour_kick', 'wr_k_tour_hero', 'wr_k_tour_lead')}
    ${phone(5, html`<p class="mk-k">${told('wr_k_mk_final')}</p><p class="mk-t">${guild?.name ?? 'Kotbo'}</p>
      <div class="mk-row"><span>Nova</span><span>2</span></div><div class="mk-row"><span>Orion</span><span>1</span></div><span class="mk-btn">${told('wr_k_mk_join')}</span>`, 'e sm')}`,

  end: () => html`
    ${headed('wr_k_end_kick', 'wr_k_end_hero', 'wr_k_end_lead')}
    ${sub(told('wr_k_end_plus'), 3)}
    <div class="ctas r" data-style="--d:4">
      ${actButton('add', told('wr_k_cta_add'))}${actButton('news', told('wr_k_cta_news'), 'secondary')}${actButton('share', told('wr_share'), 'secondary')}
    </div>`,
};

// ---- The only one of a server too small, or of a member without any other ----
const small = (info, { guildName }) => html`
  ${lead(told('wr_s_small_lead'))}
  ${hero(told('wr_s_small_hero'), { mode: 'w' })}
  ${info ? smallNumbers(info, guildName) : sub(told('wr_s_small_global'), 2)}
  ${entering(4, actButton('home', told('wr_back'), 'secondary'))}`;

const smallNumbers = (info, guildName) => html`
  ${sub(told('wr_s_small_desc', {
    guild: guildName,
    members: number(info.activeMembers),
    messages: number(info.messages),
    minMembers: number(info.minActiveMembers ?? LEAST.members),
    minMessages: number(info.minMessages ?? LEAST.messages),
  }), 2)}
  ${sub(told('wr_s_small_after'), 3)}`;

const ROUTES = { member: MEMBER, server: SERVER, global: GLOBAL, staff: STAFF, trailer: TRAILER };

// ---- On the page ----
/** Counts each number up from 0, slower and slower. */
function count(holder) {
  if (isCalm()) return;
  for (const counter of holder.querySelectorAll('[data-counts-to]')) {
    const target = Number(counter.dataset.countsTo);
    const start = performance.now() + 300;
    const step = (now) => {
      const part = Math.max(0, Math.min(1, (now - start) / 1300));
      counter.textContent = compact(Math.round(target * (1 - (1 - part) ** 3)));
      if (part < 1 && counter.isConnected) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }
}

/** One answer only; the channel is then told and the story goes on. */
function ask(holder, { top }, say, unlock) {
  const options = [...holder.querySelectorAll('[data-picks]')];
  const pick = (picked) => {
    for (const option of options) {
      const isRight = option.dataset.picks === top.channelId;
      option.disabled = true;
      option.classList.add(isRight ? 'ok' : 'no');
      if (!isRight && option !== picked) continue;
      const note = document.createElement('small');
      note.textContent = told(isRight ? 'wr_quiz_good' : 'wr_quiz_mine');
      option.append(note);
    }
    const isWon = picked.dataset.picks === top.channelId;
    const answer = holder.querySelector('[data-answer]');
    putHtml(answer, html`${hero(top.messages, { d: 0, mode: 'm' })}<p class="sub">${say('wr_m_quiz_reveal', { channel: top.name, pct: top.percent })} ${told(isWon ? 'wr_quiz_win' : 'wr_quiz_lose')}</p>`);
    count(answer);
    unlock();
  };
  for (const option of options) option.addEventListener('click', () => pick(option), { once: true });
}

/**
 * Fills `holder` with the slide `item` of `route`. `about`: `guild`, `subject`,
 * `since`, `small` and `isPublic`; `act(action)` answers its buttons, `unlock()` lets the
 * story go on after the question.
 */
export function showSlide(holder, { route, item, about, act, unlock }) {
  const name = about.subject?.displayName ?? '';
  const whole = {
    ...about,
    name,
    guildName: about.guild?.name ?? '',
    say: (key, values) => told(about.isPublic ? `${key}_pub` : key, values),
    who: name || told('wr_pub_someone'),
    whoMid: name || told('wr_pub_someone_mid'),
  };
  putHtml(holder, route === 'small' ? small(about.small, whole) : ROUTES[route][item.id](item.data, whole));
  count(holder);
  if (route === 'member' && item.id === 'favoriteChannel') ask(holder, item.data, whole.say, unlock);
  holder.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-act]');
    if (button) act(button.dataset.act);
  });
}
