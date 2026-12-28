// The recap: the numbers of the year as tiles, once the slides are over.
import { archetypeLabel, dayMonth, emojiHtml, faceHtml, html, isCustomEmoji, monthName, number, putHtml, told, weekdayName } from 'kotbo/wrapped-texts';
import { RELEASES } from 'kotbo/wrapped-stories';

function pick(slides, id) {
  const found = slides.find((slide) => slide.id === id);
  return found ? (found.data) : null;
}

export function memberRecap(snapshot, isPublic) {
  const s = snapshot.slides;
  const get = (id) => pick(s, id);
  const out = [];
  const msg = get('messages');
  if (msg) out.push({ id: 'messages', span: 4, accent: 'violet', label: told('wr_tile_messages'), value: number(msg.total), sub: told('wr_sub_top_percent', { n: msg.topPercent, rank: msg.rank, of: number(msg.ofMembers) }) });
  const peak = get('peak');
  const pers = get('personality');
  const arch = pers?.archetype ?? snapshot.archetype;
  out.push({ id: 'archetype', span: 2, accent: 'violet', label: told('wr_tile_archetype'), value: archetypeLabel(arch.id), sub: peak && arch.id === 'night_owl' ? told(isPublic ? 'wr_arch_night_percent_pub' : 'wr_arch_night_percent', { n: peak.nightPercent }) : undefined });
  const voice = get('voice');
  if (voice) out.push({ id: 'voice', span: 2, accent: 'cyan', label: told('wr_tile_voice'), value: `${number(Math.round(voice.hours))} h`, sub: voice.topChannel ? told('wr_sub_hours_in', { name: voice.topChannel.name }) : undefined });
  const streak = get('streak');
  if (streak) out.push({ id: 'streak', span: 2, accent: 'orange', label: told('wr_tile_streak'), value: told('wr_days_short', { n: streak.longestDays }), sub: told('wr_sub_streak', { from: dayMonth(streak.from), to: dayMonth(streak.to) }) });
  if (peak) {
    out.push({ id: 'peak', span: 2, accent: 'blue', label: told('wr_tile_peak'), value: `${peak.peakHour} h`, bars: { values: peak.hourly, peak: peak.peakHour } });
    out.push({ id: 'weekday', span: 1, accent: 'green', label: told('wr_tile_weekday'), value: weekdayName(peak.strongestWeekday).slice(0, 3), sub: `${peak.weekdayPercent} %` });
  }
  const ch = get('favoriteChannel');
  if (ch) out.push({ id: 'channel', span: 2, accent: 'orange', label: told('wr_tile_channel'), value: `#${ch.top.name}`, sub: `${number(ch.top.messages)} ${told('wr_tile_messages').toLowerCase()}` });
  const emojis = get('emojis');
  if (emojis?.signature) out.push({ id: 'emoji', span: 1, accent: 'rose', label: told('wr_tile_emoji'), value: emojis.signature.emoji, sub: told('wr_sub_count_times', { n: number(emojis.signature.count) }) });
  const acc = get('accomplices');
  if (acc) out.push({ id: 'accomplices', span: 2, accent: 'rose', label: told('wr_tile_accomplices'), people: acc.top.map((p) => ({ ...p, note: number(p.exchanges) })) });
  const lvl = get('levels');
  if (lvl) {
    out.push({ id: 'level', span: 3, accent: 'blue', label: told('wr_tile_level'), value: `${lvl.fromLevel} → ${lvl.toLevel}`, sub: told('wr_sub_xp', { n: number(lvl.xpGained) }) });
    out.push({ id: 'coins', span: 3, accent: 'orange', label: told('wr_tile_coins'), value: number(lvl.coinsGained) });
  }
  const ev = get('eventsGiveaways');
  if (ev) out.push({ id: 'giveaways', span: 2, accent: 'cyan', label: told('wr_tile_giveaways'), value: String(ev.giveawaysWon), sub: told('wr_sub_giveaways', { tried: ev.giveawaysEntered, events: ev.events }) });
  const md = get('markdown');
  if (md) out.push({ id: 'markdown', span: 2, accent: 'green', label: told('wr_tile_markdown'), value: `${md.percent} %` });
  const roles = get('roles');
  if (roles) out.push({ id: 'roles', span: 2, accent: 'violet', label: told('wr_tile_roles'), value: String(roles.total), sub: told('wr_sub_roles', { n: roles.gained.length }) });
  const rpg = get('rpg');
  if (rpg) out.push({ id: 'rpg', span: 3, accent: 'green', label: told('wr_tile_rpg'), value: `${rpg.level}`, sub: told('wr_sub_rpg', { battles: number(rpg.battles), dungeons: rpg.dungeons }) });
  const staff = get('staff');
  if (staff) out.push({ id: 'staff', span: 3, accent: 'orange', label: told('wr_tile_staff'), value: String(staff.ticketsHandled), sub: `${staff.absences.count} ${told('wr_m_staff_absences', { days: staff.absences.days })}` });
  return out;
}

export function serverRecap(snapshot) {
  const s = snapshot.slides;
  const get = (id) => pick(s, id);
  const out = [];
  const act = get('activity');
  if (act) out.push({ id: 'messages', span: 4, accent: 'green', label: told('wr_tile_messages'), value: number(act.messages), sub: told('wr_sub_server_activity', { voice: number(Math.round(act.voiceHours)), joined: number(act.joined), left: number(act.left) }) });
  const intro = get('intro');
  if (intro) out.push({ id: 'members', span: 2, accent: 'violet', label: told('wr_tile_members'), value: number(intro.members), sub: act?.peakMembers ? told('wr_sub_peak', { n: number(act.peakMembers.count), date: dayMonth(act.peakMembers.date) }) : undefined });
  const rec = get('recordDay');
  if (rec) out.push({ id: 'record', span: 2, accent: 'orange', label: told('wr_tile_record'), value: number(rec.messages), sub: told('wr_sub_messages_that_day', { date: dayMonth(rec.date) }) });
  const pod = get('podium');
  if (pod?.top.length) out.push({ id: 'podium', span: 2, accent: 'blue', label: told('wr_tile_podium'), people: pod.top.slice(0, 3).map((p) => ({ ...p, note: number(p.messages) })) });
  const climate = get('climate');
  if (climate && climate.pulseAverage !== null) out.push({ id: 'pulse', span: 2, accent: 'green', label: told('wr_tile_pulse'), value: String(Math.round(climate.pulseAverage)) });
  const hi = get('highlights');
  if (hi) {
    const rows = [];
    if (hi.raid) rows.push({ label: told('wr_s_hi_raid'), value: number(hi.raid.refused) });
    if (hi.giveaway) rows.push({ label: told('wr_s_hi_giveaway'), value: number(hi.giveaway.participants) });
    if (hi.reactedMessage) rows.push({ label: told('wr_s_hi_react'), value: number(hi.reactedMessage.reactions) });
    out.push({ id: 'highlights', span: 3, accent: 'cyan', label: told('wr_tile_highlights'), rows });
  }
  const st = get('staffSummary');
  if (st) out.push({ id: 'staff', span: 3, accent: 'rose', label: told('wr_tile_staff'), value: number(st.ticketsResolved), sub: st.firstResponseMedianMinutes !== null ? `${Math.round(st.firstResponseMedianMinutes)} min, ${told('wr_sub_median')}` : undefined });
  const evs = get('eventsGiveaways');
  if (evs) out.push({ id: 'events', span: 3, accent: 'rose', label: told('wr_tile_events'), value: number(evs.events), sub: told('wr_sub_server_events', { giveaways: evs.giveaways, winners: evs.winners }) });
  const re = get('reactions');
  if (re) out.push({ id: 'reactions', span: 3, accent: 'orange', label: told('wr_tile_reactions'), value: number(re.total), sub: `${told('wr_sub_mentions', { n: number(re.mentions) })}${re.top[0] && !isCustomEmoji(re.top[0].emoji) ? `, ${re.top[0].emoji}` : ''}` });
  const rpg = get('rpg');
  if (rpg) out.push({ id: 'rpg', span: 6, accent: 'green', label: told('wr_tile_rpg'), value: number(rpg.adventurers), sub: told('wr_sub_rpg', { battles: number(rpg.battles), dungeons: rpg.dungeons }) });
  out.push({ id: 'releases', span: 6, accent: 'violet', label: told('wr_tile_releases'), value: String(RELEASES.length), sub: told('wr_sub_releases_range', { from: RELEASES[0][0], to: RELEASES[RELEASES.length - 1][0] }) });
  return out;
}

export function globalRecap(snapshot) {
  const get = (id) => pick(snapshot.slides, id);
  const servers = get('servers');
  const top = get('topServer');
  const totals = get('totals');
  const out = [];
  if (servers) out.push({ id: 'servers', span: 3, accent: 'blue', label: told('wr_tile_servers'), value: number(servers.count) });
  if (top) out.push({ id: 'top', span: 3, accent: 'orange', label: told('wr_tile_top_server'), value: top.name, sub: told('wr_sub_servers_top', { n: number(top.messages) }) });
  if (totals) out.push({ id: 'totals', span: 4, accent: 'green', label: told('wr_tile_totals'), value: number(totals.messages), sub: told('wr_sub_totals', { voice: number(Math.round(totals.voiceHours)), days: totals.activeDays }) });
  out.push({ id: 'archetype', span: 2, accent: 'violet', label: told('wr_tile_archetype'), value: archetypeLabel(snapshot.archetype.id) });
  return out;
}

export function staffRecap(snapshot, viewerId) {
  const get = (id) => pick(snapshot.slides, id);
  const out = [];
  const team = get('teamReport');
  if (team) out.push({ id: 'tickets', span: 2, accent: 'cyan', label: told('wr_tile_tickets'), value: number(team.ticketsResolved), sub: told('wr_sub_tickets_sanctions', { n: team.sanctions }) });
  const first = get('firstResponse');
  if (first) {
    const gained = (first.previousYearMedianMinutes ?? 0) - first.medianMinutes;
    out.push({ id: 'fr', span: 2, accent: 'green', label: told('wr_tile_first_response'), value: `${Math.round(first.medianMinutes)} min`, sub: gained > 0 ? told('wr_sub_median_better', { n: Math.round(gained) }) : told('wr_sub_median') });
  }
  const absences = get('absences');
  if (absences) out.push({ id: 'abs', span: 2, accent: 'blue', label: told('wr_tile_absences'), value: `${Math.round(absences.plannedPercent)} %`, sub: told('wr_sub_planned', { n: absences.count }) });
  const promotions = get('promotions');
  if (promotions) out.push({ id: 'pro', span: 2, accent: 'violet', label: told('wr_tile_promotions'), value: String(promotions.items.length) });
  const arrivals = get('arrivals');
  if (arrivals) out.push({ id: 'arr', span: 2, accent: 'rose', label: told('wr_tile_arrivals'), value: String(arrivals.people.length), sub: told('wr_sub_tutorings', { n: arrivals.tutoringsDone }) });
  const meetings = get('meetingsTasks');
  if (meetings) out.push({ id: 'mt', span: 2, accent: 'orange', label: told('wr_tile_meetings'), value: String(meetings.meetings), sub: told('wr_sub_tasks', { n: number(meetings.tasksDone) }) });
  const mvp = get('mvp');
  if (mvp) out.push({ id: 'mvp', span: 3, accent: 'orange', label: told('wr_tile_mvp'), value: mvp.person.displayName ?? '—', sub: told('wr_sub_mvp', { n: mvp.tickets }) });
  const sheet = snapshot.sheets[viewerId];
  if (sheet) out.push({ id: 'sheet', span: 3, accent: 'violet', label: told('wr_tile_sheet'), value: String(sheet.ticketsHandled), sub: told('wr_sub_sheet', { n: sheet.firstResponseMedianMinutes ?? '—' }) });
  return out;
}

export function trailerRecap() {
  const first = RELEASES[0];
  const last = RELEASES[RELEASES.length - 1];
  const byMonth = new Map();
  for (const [, date] of RELEASES) byMonth.set(+date.slice(5, 7), (byMonth.get(+date.slice(5, 7)) ?? 0) + 1);
  const [busiest, count] = [...byMonth.entries()].sort((a, b) => b[1] - a[1])[0];
  const month = monthName(busiest - 1);
  const big = (key) => key.split('|');
  const rows = (keys) => keys.map((k) => { const [label, value] = big(k); return { label, value }; });
  return [
    { id: 'versions', span: 2, accent: 'violet', label: told('wr_tile_releases'), value: String(RELEASES.length), sub: told('wr_sub_releases_range', { from: dayMonth(first[1]), to: dayMonth(last[1]) }) },
    { id: 'busiest', span: 2, accent: 'blue', label: told('wr_tile_busiest'), value: month, sub: told('wr_sub_busiest', { n: count }) },
    { id: 'latest', span: 2, accent: 'orange', label: told('wr_tile_latest'), value: last[0], sub: dayMonth(last[1]) },
    { id: 'big', span: 3, accent: 'green', label: told('wr_k_big_title'), rows: rows([told('wr_k_b_raid'), told('wr_k_b_workflows'), told('wr_k_b_tower'), told('wr_k_b_site')]) },
    { id: 'end', span: 3, accent: 'rose', label: told('wr_k_big_end'), rows: rows([told('wr_k_b_free'), told('wr_k_b_custom'), told('wr_k_b_palette'), told('wr_k_b_birthdays')]) },
  ];
}

const peopleHtml = (people) => html`<div class="wr-tile__people">${people.map((person) => html`
  <div>${faceHtml(person)}<span><b>${person.displayName ?? '—'}</b>${person.note && html`<small>${person.note}</small>`}</span></div>`)}</div>`;

function barsHtml({ values, peak }, label) {
  const top = Math.max(...values, 1);
  return html`<div class="wr-tile__bars" role="img" aria-label="${label}">${values.map((value, hour) => html`<i class="${hour === peak ? 'pk' : ''}" data-style="height:${(value / top) * 100}%"></i>`)}</div>`;
}

const tileHtml = (tile, i) => html`<div class="wr-tile wr-s${tile.span} a-${tile.accent}" data-style="--k:${i}">
  <span class="l">${tile.label}</span>
  ${tile.bars && barsHtml(tile.bars, tile.value)}
  ${tile.people && peopleHtml(tile.people)}
  ${tile.rows && html`<div class="rows">${tile.rows.map((row) => html`<div><span>${row.label}</span><b>${row.value}</b></div>`)}</div>`}
  ${tile.value && html`<span class="v ${tile.value.length > 7 && !isCustomEmoji(tile.value) ? 'w' : ''}">${emojiHtml(tile.value)}</span>`}
  ${tile.sub && html`<span class="s">${tile.sub}</span>`}
</div>`;

export const showTiles = (holder, tiles) => putHtml(holder, html`${tiles.map(tileHtml)}`);
