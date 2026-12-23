// The public pages of a server (`/{guild_id}/…`), whose root is
// `[data-server-page]`: names and dresses their frame, keeps their clocks
// running and reads them again when their parts ask for it.
//   <div id="…" data-live-part="" data-refresh="30">   read again every 30 s
//   <… data-until="…" data-clock>                      time left, by the second
//   <… data-until="…" data-relative>                   the same as `in 3 hours`
//   <form data-page-search>                            its field searches as one types
// A clock writes in its own text, or in that of its `data-sentence` (`{time}`),
// and `data-over` once the time is past; what holds it in a `data-when-over` then
// says that instead, whole. It is `data-urgent` during its last hour. The root's
// `data-clock-texts` holds its units, one by one or two in a text.
import { writeDates } from 'kotbo/dates';
import { show } from 'kotbo/live-parts';
import { filled, openShell } from 'kotbo/public-look';

const root = document.querySelector('[data-server-page]');
const SECOND = 1000;
const TYPING_PAUSE = 250;
const HOUR = 3_600_000;
const DAYS_FROM_HOURS = 48;
const units = JSON.parse(root.dataset.clockTexts ?? '{}');
const relative = new Intl.RelativeTimeFormat(document.documentElement.lang, { numeric: 'always' });

const shell = root.querySelector('[data-public-shell]');
if (shell) openShell(shell, root.dataset);

/** `2j 3h`, `3h 5min`, `5min 12s` or `12s`. */
function clock(left) {
  const seconds = Math.floor(left / SECOND);
  if (units.minutesSeconds) {
    const [days, hours, minutes] = [Math.floor(seconds / 86_400), Math.floor((seconds % 86_400) / 3600), Math.floor((seconds % 3600) / 60)];
    if (days) return filled(units.daysHours, { days, hours });
    return hours ? filled(units.hoursMinutes, { hours, minutes }) : filled(units.minutesSeconds, { minutes, seconds: seconds % 60 });
  }
  const parts = [
    [units.days, Math.floor(seconds / 86_400)],
    [units.hours, Math.floor((seconds % 86_400) / 3600)],
    [units.minutes, Math.floor((seconds % 3600) / 60)],
    [units.seconds, seconds % 60],
  ];
  const first = parts.findIndex(([, count]) => count > 0);
  return (first < 0 ? parts.slice(-1) : parts.slice(first, first + 2)).map(([text, count]) => filled(text, { count })).join(' ');
}

/** `in 12 minutes`, `in 3 hours`, then `in 2 days`. */
function soon(left) {
  const minutes = Math.max(1, Math.ceil(left / 60_000));
  if (minutes < 60) return relative.format(minutes, 'minute');
  const hours = Math.round(minutes / 60);
  return hours < DAYS_FROM_HOURS ? relative.format(hours, 'hour') : relative.format(Math.round(hours / 24), 'day');
}

function writeClocks(within = document) {
  for (const place of within.querySelectorAll('[data-until]')) {
    const { until, sentence, over } = place.dataset;
    const left = new Date(until) - Date.now();
    const whole = left <= 0 && place.closest('[data-when-over]');
    if (whole) {
      whole.textContent = whole.dataset.whenOver;
      continue;
    }
    const time = place.dataset.relative === undefined ? clock(Math.max(0, left)) : soon(left);
    const text = left <= 0 && over !== undefined ? over : sentence ? filled(sentence, { time }) : time;
    if (place.textContent !== text) place.textContent = text;
    place.toggleAttribute('data-urgent', left <= HOUR);
  }
}
writeClocks();
setInterval(writeClocks, SECOND);

let reading;
function readLater() {
  clearTimeout(reading);
  const every = Number(document.querySelector('[data-refresh]')?.dataset.refresh);
  if (!every) return;
  reading = setTimeout(async () => {
    if (!document.hidden) await show(location.href, { isAsked: false });
    readLater();
  }, every * SECOND);
}
readLater();

// What was opened stays open in the part read again.
const opened = new Map();
document.addEventListener('toggle', ({ target }) => {
  if (target instanceof HTMLDetailsElement && target.id) opened.set(target.id, target.open);
}, true);
document.addEventListener('kotbo:replaced', ({ target }) => {
  for (const details of target.querySelectorAll('details[id]')) {
    if (opened.has(details.id)) details.open = opened.get(details.id);
  }
  writeDates(target);
  writeClocks(target);
});

const search = root.querySelector('[data-page-search]');
if (search) {
  const field = search.querySelector('input');
  let typing;
  const look = () => {
    clearTimeout(typing);
    const address = new URL(location.href);
    const asked = field.value.trim();
    if (asked) address.searchParams.set(field.name, asked);
    else address.searchParams.delete(field.name);
    if (address.href !== location.href) show(address.href);
  };
  field.addEventListener('input', () => {
    clearTimeout(typing);
    typing = setTimeout(look, TYPING_PAUSE);
  });
  search.addEventListener('submit', (event) => {
    event.preventDefault();
    look();
  });
}
