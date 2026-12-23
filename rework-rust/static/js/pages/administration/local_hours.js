// The hours of the console where the browser is; the server writes them in Paris:
//   <div data-local-hours="[instants]">   around a `series_chart`, one for each slot
//   <div data-local-heat="{…}">           around an `admin_heatmap`, a `Local` of
//                                         `pages/administration/server_sheet/activity.rs`
const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
const HOURS = 24;
const DAYS = 7;
/** The faintest slot with something in it, as `activity.rs`. */
const FAINTEST = 0.12;

const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name]);

function writeHours(chart) {
  const local = new Map();
  const instants = JSON.parse(chart.dataset.localHours);
  for (const [at, title] of [...chart.querySelectorAll('.chart__slot title')].entries()) {
    const [hour, ...values] = title.textContent.split('\n');
    local.set(hour, new Date(instants[at]).toLocaleTimeString(LANGUAGE, { hour: '2-digit', minute: '2-digit' }));
    title.textContent = [local.get(hour), ...values].join('\n');
  }
  for (const name of chart.querySelectorAll('.chart__names span')) name.textContent = local.get(name.textContent.trim()) ?? name.textContent;
}

/** `grid`, a line for each day in hours of UTC, at the hours of the browser. */
function moved(grid) {
  const offset = Math.round(-new Date().getTimezoneOffset() / 60);
  const local = Array.from({ length: DAYS }, () => Array(HOURS).fill(0));
  for (const [day, hours] of grid.entries()) {
    for (const [hour, count] of hours.entries()) {
      const target = hour + offset;
      const onDay = (day + Math.floor(target / HOURS) + DAYS) % DAYS;
      local[onDay][(target + HOURS) % HOURS] += count;
    }
  }
  return local;
}

function drawHeat(heat) {
  const { grid, days, said_days: saidDays, hour: named, slot, peak } = JSON.parse(heat.dataset.localHeat);
  const counts = moved(grid).flat();
  const highest = Math.max(1, ...counts);
  const hourOf = (at) => filled(named, { n: at % HOURS });
  for (const [at, cell] of [...heat.querySelectorAll('.admin-heatmap__cell')].entries()) {
    const count = counts[at];
    cell.style.setProperty('--level', count ? FAINTEST + (1 - FAINTEST) * (count / highest) : 0);
    cell.title = filled(slot, { day: days[Math.floor(at / HOURS)], hour: hourOf(at), n: count.toLocaleString(LANGUAGE) });
  }
  const said = heat.querySelector('.admin-heatmap__peak');
  const busiest = counts.indexOf(Math.max(...counts));
  if (said) said.textContent = filled(peak, { day: saidDays[Math.floor(busiest / HOURS)], hour: hourOf(busiest) });
}

function write(root) {
  root.querySelectorAll('[data-local-hours]').forEach(writeHours);
  root.querySelectorAll('[data-local-heat]').forEach(drawHeat);
}

write(document);
document.addEventListener('kotbo:replaced', ({ target }) => write(target));
