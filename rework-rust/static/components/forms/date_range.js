// `components/forms/date_range.html`: `DateRangePicker.svelte` and `dateRange.ts` of
// `@kotbo/ui`. Two clicks: the start, then the end, put in order. By keyboard: arrows,
// Home and End, Page Up and Page Down (a year with Shift), Escape to cancel. Weeks start
// on Monday; the days are those of the browser.
const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
const calm = matchMedia('(prefers-reduced-motion: reduce)');

const startOfDay = (date) => new Date(date.getFullYear(), date.getMonth(), date.getDate());
const addDays = (date, count) => new Date(date.getFullYear(), date.getMonth(), date.getDate() + count);
/** Whole days from one to the other, whatever the clocks do meanwhile. */
const daysBetween = (a, b) => Math.round((Date.UTC(b.getFullYear(), b.getMonth(), b.getDate()) - Date.UTC(a.getFullYear(), a.getMonth(), a.getDate())) / 864e5);
const isSameDay = (a, b) => Boolean(a && b) && daysBetween(a, b) === 0;
const inOrder = (a, b) => (daysBetween(a, b) < 0 ? [b, a] : [a, b]);

const two = (number) => String(number).padStart(2, '0');
const written = (date) => (date ? `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}` : '');
function dayOf(key) {
  const [year, month, day] = (key ?? '').split('-').map(Number);
  return day ? new Date(year, month - 1, day) : null;
}

const said = (date, options) => date.toLocaleDateString(LANGUAGE, options);
const capital = (text) => text.charAt(0).toUpperCase() + text.slice(1);

function make(tag, className, attributes = {}, ...children) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (tag === 'button') node.type = 'button';
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  node.append(...children);
  return node;
}

const PRESETS = {
  today: (day) => [day, day],
  yesterday: (day) => [addDays(day, -1), addDays(day, -1)],
  last7: (day) => [addDays(day, -6), day],
  last30: (day) => [addDays(day, -29), day],
  this_month: (day) => [new Date(day.getFullYear(), day.getMonth(), 1), day],
  last_month: (day) => [new Date(day.getFullYear(), day.getMonth() - 1, 1), new Date(day.getFullYear(), day.getMonth(), 0)],
};

/** Where `day` stands in the range; `hover` stands for an end not picked yet. */
function placeOf(day, from, to, hover) {
  if (!from) return '';
  const end = to ?? hover;
  if (!end) return isSameDay(day, from) ? 'single' : '';
  const [first, last] = inOrder(from, end);
  if (isSameDay(first, last)) return isSameDay(day, first) ? 'single' : '';
  if (isSameDay(day, first)) return 'start';
  if (isSameDay(day, last)) return 'end';
  return daysBetween(first, day) > 0 && daysBetween(day, last) > 0 ? 'mid' : '';
}

function dress(root) {
  if (root.dataset.isDressed !== undefined) return;
  root.dataset.isDressed = '';
  const texts = JSON.parse(root.dataset.texts);
  const part = (name) => root.querySelector(`[data-part="${name}"]`);
  const [sentFrom, sentTo] = ['from', 'to'].map((name) => root.querySelector(`input[name="${name}"]`));
  const body = part('body');
  const title = part('title');
  const today = startOfDay(new Date());
  const oldest = dayOf(root.dataset.oldest);
  const latest = dayOf(root.dataset.latest);

  let level;
  let from;
  let to;
  let hover;
  let focused;
  let year;
  let month;
  /** The way the last move went: the next grid comes from there. */
  let way;

  const isOut = (day) => Boolean((oldest && daysBetween(oldest, day) < 0) || (latest && daysBetween(day, latest) < 0));
  const within = (day) => {
    if (oldest && daysBetween(oldest, day) < 0) return oldest;
    return latest && daysBetween(day, latest) < 0 ? latest : startOfDay(day);
  };
  const lookAt = (day) => {
    year = day.getFullYear();
    month = day.getMonth();
  };
  const firstYear = () => year - (((year % 12) + 12) % 12);

  /** What changes as days are picked or gone over: the buttons stay. */
  function paint() {
    for (const button of body.querySelectorAll('[data-day]')) {
      const day = dayOf(button.dataset.day);
      const place = placeOf(day, from, to, to ? null : hover);
      const isEdge = ['start', 'end', 'single'].includes(place);
      const cell = button.parentElement;
      cell.dataset.place = place;
      cell.setAttribute('aria-selected', String(place !== ''));
      button.classList.toggle('is-edge', isEdge);
      button.setAttribute('aria-pressed', String(isEdge));
      button.tabIndex = isSameDay(day, focused) ? 0 : -1;
    }
    const short = { day: 'numeric', month: 'short', year: 'numeric' };
    part('from').textContent = from ? said(from, short) : texts.start;
    part('to').textContent = to ? said(to, short) : texts.end;
    const count = from && to ? daysBetween(from, to) + 1 : 0;
    part('count').textContent = count ? (count === 1 ? texts.day : texts.days).replace('{count}', count) : texts.pick;
    part('apply').disabled = !count;
    sentFrom.value = count ? written(from) : '';
    sentTo.value = count ? written(to) : '';
  }

  function daysGrid(label) {
    // January 5th, 2026: a Monday.
    const weekdays = Array.from({ length: 7 }, (_, index) => new Date(2026, 0, 5 + index));
    const lead = (new Date(year, month, 1).getDay() + 6) % 7;
    const length = new Date(year, month + 1, 0).getDate();
    const cells = Array.from({ length: Math.ceil((lead + length) / 7) * 7 }, (_, index) => {
      const number = index - lead + 1;
      if (number < 1 || number > length) return make('div', '', { role: 'gridcell', 'aria-hidden': 'true' });
      const day = new Date(year, month, number);
      const button = make('button', 'date-range__day', { 'data-day': written(day), 'aria-label': said(day, { day: 'numeric', month: 'long', year: 'numeric' }) }, String(number));
      if (isOut(day)) button.setAttribute('aria-disabled', 'true');
      if (isSameDay(day, today)) {
        button.classList.add('is-now');
        button.setAttribute('aria-current', 'date');
      }
      return make('div', 'date-range__cell', { role: 'gridcell' }, button);
    });
    const rows = Array.from({ length: cells.length / 7 }, (_, index) => make('div', 'date-range__row', { role: 'row' }, ...cells.slice(index * 7, index * 7 + 7)));
    return make('div', 'date-range__grid', { role: 'grid', 'aria-label': label },
      make('div', 'date-range__row date-range__weekdays', { role: 'row' },
        ...weekdays.map((day) => make('span', '', { role: 'columnheader', 'aria-label': said(day, { weekday: 'long' }) }, said(day, { weekday: 'narrow' })))),
      ...rows);
  }

  const bigButton = (attributes, isNow, isPicked, text) => make('button', `date-range__big${isNow ? ' is-now' : ''}`, { ...attributes, 'aria-pressed': String(isPicked) }, text);

  function monthsGrid() {
    return make('div', 'date-range__grid date-range__track', {}, ...Array.from({ length: 12 }, (_, index) => {
      const first = new Date(year, index, 1);
      return bigButton({ 'data-month': index, 'aria-label': said(first, { month: 'long', year: 'numeric' }) },
        year === today.getFullYear() && index === today.getMonth(),
        year === focused.getFullYear() && index === focused.getMonth(),
        capital(said(first, { month: 'short' })));
    }));
  }

  function yearsGrid() {
    return make('div', 'date-range__grid date-range__track', {}, ...Array.from({ length: 12 }, (_, index) => {
      const each = firstYear() + index;
      return bigButton({ 'data-year': each }, each === today.getFullYear(), each === focused.getFullYear(), String(each));
    }));
  }

  function draw({ isMoving = true } = {}) {
    let name = String(year);
    if (level === 'days') name = capital(said(new Date(year, month, 1), { month: 'long', year: 'numeric' }));
    else if (level === 'years') name = `${firstYear()} – ${firstYear() + 11}`;
    title.firstElementChild.textContent = name;
    title.disabled = level === 'years';
    if (level === 'years') title.removeAttribute('aria-label');
    else title.setAttribute('aria-label', `${name}. ${level === 'days' ? texts.choose_month : texts.choose_year}`);
    root.querySelector('[data-moves="-1"]').setAttribute('aria-label', texts[`${level}_before`]);
    root.querySelector('[data-moves="1"]').setAttribute('aria-label', texts[`${level}_after`]);
    const grid = level === 'days' ? daysGrid(name) : level === 'months' ? monthsGrid() : yearsGrid();
    body.replaceChildren(grid);
    if (isMoving && !calm.matches) {
      grid.animate([{ opacity: 0, transform: `translateX(${way * 32}px)` }, { opacity: 1, transform: 'none' }], { duration: 180, easing: 'cubic-bezier(0.33, 1, 0.68, 1)' });
    }
    paint();
  }

  /** Back to what the server said is picked. */
  function restart() {
    level = 'days';
    from = dayOf(root.dataset.from);
    to = dayOf(root.dataset.to);
    hover = null;
    focused = within(to ?? from ?? today);
    way = 0;
    lookAt(focused);
    draw({ isMoving: false });
  }

  function move(step) {
    way = step;
    if (level === 'days') lookAt(new Date(year, month + step, 1));
    else year += step * (level === 'months' ? 1 : 12);
    draw();
  }

  /** The focus follows: what is picked there, else the first one. */
  function show(next) {
    level = next;
    draw();
    (body.querySelector('[aria-pressed="true"]') ?? body.querySelector('button')).focus();
  }

  function pick(day) {
    if (isOut(day)) return;
    focused = day;
    if (!from || to) {
      from = day;
      to = null;
    } else {
      [from, to] = inOrder(from, day);
    }
    hover = null;
    paint();
  }

  function pickPreset(name) {
    [from, to] = inOrder(...PRESETS[name](startOfDay(new Date())).map(within));
    focused = to;
    hover = null;
    const isMoving = level !== 'days';
    level = 'days';
    lookAt(to);
    draw({ isMoving });
  }

  function dayFrom(day, { key, shiftKey }) {
    const column = (day.getDay() + 6) % 7;
    const steps = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7, Home: -column, End: 6 - column };
    if (key in steps) return addDays(day, steps[key]);
    const side = { PageUp: -1, PageDown: 1 }[key];
    if (!side) return null;
    const target = new Date(day.getFullYear() + (shiftKey ? side : 0), day.getMonth() + (shiftKey ? 0 : side), day.getDate());
    // A 31st in a shorter month goes past it: its last day then.
    return target.getDate() === day.getDate() ? target : new Date(target.getFullYear(), target.getMonth(), 0);
  }

  root.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') {
      // Only this is cancelled, not the popover around it.
      event.preventDefault();
      event.stopPropagation();
      root.dispatchEvent(new Event('range:cancel', { bubbles: true }));
      return;
    }
    // The menu around it moves with the arrows too.
    if (event.key.startsWith('Arrow')) event.stopPropagation();
    const button = event.target.closest('[data-day]');
    const wanted = button && dayFrom(dayOf(button.dataset.day), event);
    if (!wanted) return;
    event.preventDefault();
    focused = within(wanted);
    if (from && !to) hover = focused;
    if (focused.getFullYear() !== year || focused.getMonth() !== month) {
      way = focused > new Date(year, month, 1) ? 1 : -1;
      lookAt(focused);
      draw();
    } else {
      paint();
    }
    body.querySelector(`[data-day="${written(focused)}"]`)?.focus();
  });

  root.addEventListener('click', ({ target }) => {
    const button = target.closest('button');
    if (!button) return;
    const { day, month: ofMonth, year: ofYear, moves, preset, part: named } = button.dataset;
    if (day) pick(dayOf(day));
    else if (ofMonth) {
      month = Number(ofMonth);
      way = 0;
      show('days');
    } else if (ofYear) {
      year = Number(ofYear);
      way = 0;
      show('months');
    } else if (moves) move(Number(moves));
    else if (preset) pickPreset(preset);
    else if (named === 'title') show(level === 'days' ? 'months' : 'years');
    else if (named === 'cancel') root.dispatchEvent(new Event('range:cancel', { bubbles: true }));
  });

  body.addEventListener('mouseover', ({ target }) => {
    const button = target.closest('[data-day]');
    if (!button) return;
    const day = dayOf(button.dataset.day);
    hover = isOut(day) ? null : day;
    if (from && !to) paint();
  });
  body.addEventListener('mouseleave', () => {
    hover = null;
    if (from && !to) paint();
  });
  body.addEventListener('focusin', ({ target }) => {
    if (!target.dataset.day) return;
    focused = dayOf(target.dataset.day);
    for (const button of body.querySelectorAll('[data-day]')) button.tabIndex = button === target ? 0 : -1;
  });
  root.closest('form')?.addEventListener('reset', restart);
  restart();
}

const dressAll = (within) => within.querySelectorAll('[data-date-range]').forEach(dress);
dressAll(document);
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));
