// The slides of the staff.
import { dayMonth, faceHtml, html, minutesLabel, told } from 'kotbo/wrapped-texts';
import { TILTS, lead, kick, entering, actButton, hero, foot, rank, ring } from './pieces.js';

// ---- The staff's: the team, then the sheet of who looks ----
const sheetRow = (label, value, under) => html`<div class="list-row">
  <span class="list-row__text"><span class="list-row__label">${label}</span>${under && html`<span class="list-row__description">${under}</span>`}</span>
  <span>${value}</span>
</div>`;
const counted = (value, one, several) => html`<span><b>${value}</b>${told(value === 1 ? one : several)}</span>`;

export const STAFF = {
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
