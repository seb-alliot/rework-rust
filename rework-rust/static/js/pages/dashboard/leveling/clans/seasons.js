// The seasons of the clans: `components/clans/seasons.html`. Counts the time the
// season has left, and plans it: the dates are written where the member is, whose
// zone is sent with them.
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
/** A season chained after one whose length isn't known. */
const USUAL_LENGTH = 90 * DAY;

const language = document.documentElement.lang;
// Those of the tab, drawn again when it is saved.
let form;
let startDate;
let startTime;
let endDate;
let endTime;
let saved;
let text = {};

const filled = (name, values) => text[name].replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');
const written = (instant) => new Date(instant).toLocaleDateString(language, { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' });

function timeLeft(end) {
  if (!end) return text.clan_season_unplanned;
  const left = new Date(end).getTime() - Date.now();
  if (left <= 0) return text.clan_season_ended;
  return filled('clan_season_ends_in', {
    days: Math.floor(left / DAY),
    hours: Math.floor((left % DAY) / HOUR),
    minutes: Math.floor((left % HOUR) / MINUTE),
  });
}

function drawSeason() {
  const season = document.querySelector('.clan-countdown');
  if (!season) return;
  text = JSON.parse(season.dataset.drawn);
  const { startsAt, endsAt } = season.dataset;
  season.querySelector('[data-time-left]').textContent = timeLeft(endsAt);
  season.querySelector('[data-period]').hidden = !(startsAt && endsAt);
  if (!startsAt || !endsAt) return;
  season.querySelector('[data-period-start]').textContent = filled('clan_season_start_label', { date: written(startsAt) });
  season.querySelector('[data-period-end]').textContent = filled('clan_season_end_label', { date: written(endsAt) });
}

/** `date` as the fields hold it: the member's own time, with no zone. */
function local(date) {
  const shifted = new Date(date.getTime() - date.getTimezoneOffset() * MINUTE).toISOString();
  return [shifted.slice(0, 10), shifted.slice(11, 16)];
}

function fill(start, end) {
  [startDate.value, startTime.value] = start ? local(start) : ['', '00:00'];
  [endDate.value, endTime.value] = end ? local(end) : ['', '00:00'];
  check();
}

/** The instant of a date and its time, or nothing when they make none. */
function instantOf(date, time) {
  if (!date.value) return null;
  const instant = new Date(`${date.value}T${time.value || '00:00'}`);
  return Number.isNaN(instant.getTime()) ? null : instant;
}

function check() {
  const [start, end] = [instantOf(startDate, startTime), instantOf(endDate, endTime)];
  const refused = !start || !end ? (startDate.value && endDate.value ? text.clan_err_invalid_dates : '')
    : start >= end ? text.clan_err_end_before_start : '';
  endDate.setCustomValidity(refused);
  const forgets = form.querySelector('[data-forgets]');
  if (forgets) forgets.disabled = !saved.start && !saved.end && !startDate.value && !endDate.value;
}

const validDate = (instant) => (instant && !Number.isNaN(new Date(instant).getTime()) ? new Date(instant) : null);

document.addEventListener('input', ({ target }) => form && target.form === form && check());
document.addEventListener('click', ({ target }) => {
  if (!form?.contains(target)) return;
  const months = Number(target.closest('[data-months]')?.dataset.months);
  if (months) {
    const [start, end] = [new Date(), new Date()];
    end.setMonth(end.getMonth() + months);
    fill(start, end);
  } else if (target.closest('[data-chains]')) {
    // The next season, right after the planned one and as long as it.
    const start = new Date(saved.end);
    const length = saved.start ? start - new Date(saved.start) : 0;
    fill(start, new Date(start.getTime() + (length > 0 ? length : USUAL_LENGTH)));
  }
});

function start() {
  drawSeason();
  const shown = document.getElementById('clan-planning');
  if (shown === form) return;
  form = shown;
  if (!form) return;
  ({ startDate, startTime, endDate, endTime } = form.elements);
  form.elements.timezone.value = Intl.DateTimeFormat().resolvedOptions().timeZone;
  saved = { start: form.dataset.startsAt, end: form.dataset.endsAt };
  fill(validDate(saved.start), validDate(saved.end));
}
start();
setInterval(drawSeason, MINUTE);
// The tab, or its season alone, drawn again.
document.addEventListener('kotbo:added', start);
