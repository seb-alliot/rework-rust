// The planning: what its links and its declared forms can't do alone.
import { send } from 'kotbo/send';
import { instantIn } from 'kotbo/zoned-time';

const MINUTE = 60_000;
const DAY_MINUTES = 24 * 60;
/** Where a click on the grid falls, in minutes. */
const STEP = 30;
/** A meeting begun this long before may still be under way. */
const LONGEST_MEETING = 6 * 60 * MINUTE;
const PATIENCE = 300;
const FIRST_HOUR_SEEN = 8;
const KEPT = ['view', 'who', 'hide', 'colors', 'weekend'];
const VIEW_KEY = `kotbo.planning.${document.body.dataset.guild}`;
const LATER_KEY = 'kotbo.planning.snoozed';
const DRAFT_KEY = 'kotbo.planning.draft';

const page = document.querySelector('.plan');
const lang = document.documentElement.lang;

/* The view, the people and the layers are those of the last visit. */
function stored(storage, key) {
  try {
    return JSON.parse(storage.getItem(key)) ?? {};
  } catch {
    return {};
  }
}
const query = new URLSearchParams(location.search);
if (!location.search) {
  const last = Object.entries(stored(localStorage, VIEW_KEY)).filter(([name]) => KEPT.includes(name));
  if (last.length) location.replace(`?${new URLSearchParams(last)}`);
} else {
  localStorage.setItem(VIEW_KEY, JSON.stringify(Object.fromEntries(KEPT.filter((name) => query.has(name)).map((name) => [name, query.get(name)]))));
}

/* The grid opens on the working hours; a click on it adds something there. */
const scroll = page.querySelector('[data-plan-scroll]');
if (scroll) scroll.scrollTop = (scroll.scrollHeight * (FIRST_HOUR_SEEN - 0.25)) / 24;
page.addEventListener('click', (event) => {
  const column = event.target.closest('[data-adds]');
  if (!column || event.target.closest('a')) return;
  const { top, height } = column.getBoundingClientRect();
  const minutes = Math.min(DAY_MINUTES - STEP, Math.floor(((event.clientY - top) / height) * DAY_MINUTES / STEP) * STEP);
  const at = new Date(minutes * MINUTE).toISOString().slice(11, 16);
  const address = new URL(column.dataset.adds, location.href);
  address.searchParams.set('at', `${column.dataset.day}T${at}`);
  location.assign(address);
});

/* ← → and N. */
document.addEventListener('keydown', (event) => {
  if (event.metaKey || event.ctrlKey || event.altKey || document.querySelector('dialog[open], :popover-open')) return;
  if (event.target.closest('input, textarea, select')) return;
  const link = [...document.querySelectorAll('[data-key]')].find(({ dataset }) => dataset.key.toLowerCase() === event.key.toLowerCase());
  if (!link) return;
  event.preventDefault();
  link.click();
});

/* What is shown. */
const display = document.querySelector('[data-plan-display]');
const layers = [...display.querySelectorAll('[data-layer]')];
const people = [...display.querySelectorAll('[data-person]')];
const groups = [...display.querySelectorAll('[data-picks-all]')].map((all) => ({ all, members: [...all.closest('fieldset').querySelectorAll('[data-person]')] }));

function followGroups() {
  for (const { all, members } of groups) {
    const picked = members.filter(({ checked }) => checked).length;
    all.checked = picked === members.length;
    all.indeterminate = picked > 0 && !all.checked;
  }
}
const picksOf = () => [...layers, ...people].map(({ checked }) => checked).join();
const opened = picksOf();
followGroups();
display.addEventListener('change', ({ target }) => {
  const group = groups.find(({ all }) => all === target);
  for (const member of group?.members ?? []) member.checked = target.checked;
  followGroups();
});
display.addEventListener('submit', () => {
  const picked = people.filter(({ checked }) => checked);
  display.elements.hide.value = layers.filter(({ checked }) => !checked).map(({ value }) => value).join();
  display.elements.who.value = picked.length === people.length || !picked.length ? 'all' : picked.map(({ value }) => value).join();
});
display.addEventListener('toggle', ({ newState }) => {
  if (newState === 'closed' && picksOf() !== opened) display.requestSubmit();
});

/* The meeting of today without an answer, unless it was put off. */
const invite = document.querySelector('[data-plan-invite]');
if (invite) {
  const id = invite.dataset.planInvite;
  const startsAt = Date.parse(invite.dataset.starts);
  const show = () => {
    const now = Date.now();
    invite.hidden = now >= startsAt || (stored(localStorage, LATER_KEY)[id] ?? 0) > now;
  };
  show();
  setInterval(show, MINUTE / 2);
  invite.addEventListener('click', async ({ target }) => {
    const later = target.closest('[data-later]')?.dataset.later;
    if (!later) return;
    const now = Date.now();
    const wanted = later === 'before' ? startsAt - 15 * MINUTE : now + Number(later) * MINUTE;
    // Never once it has begun.
    const at = Math.max(now + MINUTE, Math.min(wanted, startsAt - MINUTE));
    try {
      await send('POST', invite.dataset.reminders, { ...JSON.parse(invite.dataset.reminder), targetTime: new Date(at).toISOString() });
    } catch ({ reason }) {
      return alert(reason || document.body.dataset.saveFailed);
    }
    const waiting = Object.entries(stored(localStorage, LATER_KEY)).filter(([, until]) => until > now);
    localStorage.setItem(LATER_KEY, JSON.stringify({ ...Object.fromEntries(waiting), [id]: at }));
    show();
  });
}

/* The forms. Times are handled as they are written, whatever the zone. */
const asUtc = (written) => new Date(`${written}Z`);
const written = (date) => date.toISOString().slice(0, 16);
const zoneOf = (form) => form.elements.timezone?.value || form.dataset.zone;

function followDates(form) {
  const dates = form.querySelector('[data-plan-dates]');
  const start = dates.querySelector('[data-starts]');
  const end = dates.querySelector('[data-ends]');
  const chips = [...form.querySelectorAll('[data-minutes]')];
  let length = end ? asUtc(end.value) - asUtc(start.value) : 0;

  function check() {
    const { past, order } = dates.dataset;
    const isPast = past && start.value && instantIn(zoneOf(form), start.value) <= new Date();
    start.setCustomValidity(isPast ? past : '');
    end?.setCustomValidity(end.value && end.value <= start.value ? order : '');
    for (const chip of chips) chip.setAttribute('aria-pressed', String(Number(chip.dataset.minutes) * MINUTE === length));
  }
  function last(minutes) {
    end.value = written(new Date(asUtc(start.value).getTime() + minutes));
  }
  // A start moved takes its end along.
  start.addEventListener('change', () => {
    if (end && start.value && length > 0) last(length);
  });
  form.addEventListener('change', () => {
    if (end?.value && start.value) length = asUtc(end.value) - asUtc(start.value);
    check();
  });
  for (const chip of chips) {
    chip.addEventListener('click', () => {
      if (!start.value) return;
      last(Number(chip.dataset.minutes) * MINUTE);
      end.dispatchEvent(new Event('change', { bubbles: true }));
    });
  }
  // A date left as it was may be past by now.
  form.addEventListener('click', check);
  check();
}

/** `value` moved to its `index`th occurrence, the hour staying the same. */
function moved(value, rule, index) {
  const date = asUtc(value);
  if (rule === 'monthly') date.setUTCMonth(date.getUTCMonth() + index);
  else date.setUTCDate(date.getUTCDate() + index * (rule === 'biweekly' ? 14 : 7));
  return written(date);
}

function repeat(form) {
  form.addEventListener('kotbo:write', ({ detail }) => {
    const { repeat: rule, times } = form.elements;
    if (!rule?.value) return;
    const [body] = detail.bodies;
    const names = form.dataset.instants.split(' ');
    detail.bodies = Array.from({ length: Number(times.value) }, (_, index) => ({
      ...body,
      ...Object.fromEntries(names.map((name) => [name, instantIn(zoneOf(form), moved(form.elements[name].value, rule.value, index)).toISOString()])),
    }));
  });
}

/** Who is away at that time, and what is already there. */
function sayWhoIsBusy(form) {
  const line = form.querySelector('[data-plan-busy]');
  if (!line) return;
  let timer;
  let turn = 0;
  const nameOf = (person) => person?.displayName || person?.username || '';
  async function look() {
    const asked = ++turn;
    const from = form.querySelector('[data-starts]').value;
    if (!from) return;
    const start = instantIn(zoneOf(form), from);
    const until = form.querySelector('[data-ends]')?.value;
    const end = until ? instantIn(zoneOf(form), until) : new Date(start.getTime() + 30 * MINUTE);
    if (end <= start) return;
    const span = new URLSearchParams({ start: new Date(start - LONGEST_MEETING).toISOString(), end: end.toISOString() });
    const found = await fetch(`${form.dataset.planForm}?${span}`).then((response) => (response.ok ? response.json() : null)).catch(() => null);
    if (asked !== turn || !found) return;
    const isThen = (from, to) => new Date(from) < end && (to ? new Date(to) : new Date(Date.parse(from) + 30 * MINUTE)) > start;
    const absents = (found.absences ?? []).filter((absence) => absence.status !== 'REJECTED' && isThen(absence.startDate, absence.endDate ?? (absence.isIndefinite ? end : null))).map(({ staffMember }) => nameOf(staffMember));
    const time = new Intl.DateTimeFormat(lang, { hour: '2-digit', minute: '2-digit', timeZone: zoneOf(form) });
    const items = [
      ...(found.meetings ?? []).filter((meeting) => isThen(meeting.scheduledAt, meeting.endedAt ?? new Date(Date.parse(meeting.scheduledAt) + 60 * MINUTE))),
      ...(found.calls ?? []).filter((call) => isThen(call.scheduledAt, call.endedAt)),
    ].map(({ title, scheduledAt }) => `${title} (${time.format(new Date(scheduledAt))})`);
    const said = [
      absents.length && line.dataset.absents.replace('{names}', () => [...new Set(absents)].join(', ')),
      items.length && line.dataset.conflicts.replace('{items}', () => items.join(', ')),
    ].filter(Boolean);
    line.replaceChildren(...said.map((text) => Object.assign(document.createElement('p'), { textContent: text })));
    line.hidden = !said.length;
  }
  const lookSoon = () => {
    clearTimeout(timer);
    timer = setTimeout(look, PATIENCE);
  };
  form.addEventListener('change', ({ target }) => target.matches('[data-starts], [data-ends], [name="timezone"]') && lookSoon());
  lookSoon();
}

for (const form of document.querySelectorAll('[data-plan-form]')) {
  followDates(form);
  repeat(form);
  sayWhoIsBusy(form);
}

for (const select of document.querySelectorAll('[data-plan-zones]')) {
  const zones = Intl.supportedValuesOf?.('timeZone') ?? [];
  select.append(...zones.filter((zone) => zone !== select.dataset.planZones).map((zone) => new Option(zone.replaceAll('_', ' '), zone)));
}

/* What was written stays when another kind of item is picked. */
const kept = document.querySelectorAll('#plan-new [data-kept]');
const draft = stored(sessionStorage, DRAFT_KEY);
sessionStorage.removeItem(DRAFT_KEY);
for (const field of kept) field.value ||= draft[field.dataset.kept] ?? '';
document.querySelector('#plan-new .tabs')?.addEventListener('click', ({ target }) => {
  const kind = target.closest('a');
  const start = document.querySelector('#plan-new [data-starts]')?.value;
  if (kind && start) {
    const address = new URL(kind.href);
    address.searchParams.set('at', start);
    kind.href = address;
  }
  sessionStorage.setItem(DRAFT_KEY, JSON.stringify({ ...draft, ...Object.fromEntries([...kept].map((field) => [field.dataset.kept, field.value])) }));
});

/* Members picked one by one. */
for (const picked of document.querySelectorAll('[data-plan-members]')) {
  const box = picked.parentElement.querySelector('[data-member-search]');
  const [shown, value] = box.querySelectorAll('input');
  value.dataset.unsent = '';
  value.addEventListener('change', () => {
    if (!value.value) return;
    const id = value.value;
    if (![...picked.querySelectorAll('input')].some((input) => input.value === id)) {
      const input = Object.assign(document.createElement('input'), { type: 'checkbox', name: picked.dataset.planMembers, value: id, checked: true });
      const chip = Object.assign(document.createElement('label'), { className: 'plan-chip' });
      chip.append(input, shown.value);
      picked.append(chip);
    }
    // Once `member_search.js` is done with this one.
    setTimeout(() => box.dispatchEvent(new Event('kotbo:clear')));
  });
}

/* What goes with a meeting that is deleted. */
document.getElementById('plan-delete')?.addEventListener('change', () => {
  const dialog = document.getElementById('plan-delete');
  const button = dialog.querySelector('[data-plan-deletes]');
  const boxes = [...dialog.querySelectorAll('[data-with]')];
  button.dataset.writes = `${button.dataset.planDeletes}?${new URLSearchParams(boxes.map(({ dataset, checked }) => [dataset.with, checked]))}`;
});

/* The planning in another calendar. */
const link = document.querySelector('[data-plan-link]');
if (link) {
  const address = new URL(link.dataset.planLink, location.origin).href;
  const webcal = address.replace(/^https?:/, 'webcal:');
  link.textContent = address;
  const places = {
    google: `https://calendar.google.com/calendar/r?cid=${encodeURIComponent(webcal)}`,
    apple: webcal,
    outlook: `https://outlook.live.com/calendar/0/addfromweb?url=${encodeURIComponent(address)}&name=Kotbo`,
  };
  for (const button of document.querySelectorAll('[data-follows]')) button.href = places[button.dataset.follows];
}

/* The absences and the notes, in a file. */
const cell = (value) => {
  const text = String(value ?? '');
  // A spreadsheet would run a text that starts like a formula.
  return `"${(/^[=+\-@\t\r]/.test(text) ? `'${text}` : text).replaceAll('"', '""')}"`;
};
const nameIn = (person, id) => person?.displayName || person?.username || id || '';

function rowsOf({ absences = [], notes = [] }) {
  return [
    ...absences.map((absence) => ['ABSENCE', absence.startDate, absence.endDate, nameIn(absence.staffMember, absence.staffUserId), '', `${absence.type ?? ''} (${absence.status ?? ''})`.trim(), absence.reason ?? absence.message, absence.decisionNote]),
    ...notes.map((note) => ['NOTE_STAFF', note.createdAt, '', nameIn(note.staffMember, note.staffUserId), nameIn(note.author, note.authorUserId), 'NOTE', note.content, '']),
  ];
}

function download(name, type, content) {
  const anchor = Object.assign(document.createElement('a'), { download: name, href: URL.createObjectURL(new Blob([content], { type })) });
  anchor.click();
  setTimeout(() => URL.revokeObjectURL(anchor.href), MINUTE);
}

const exports = document.querySelector('[data-plan-exports]');
exports?.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-exports]');
  if (!button) return;
  const { planExports, columns, empty } = exports.dataset;
  button.disabled = true;
  const found = await fetch(planExports).then((response) => (response.ok ? response.json() : null)).catch(() => null);
  button.disabled = false;
  if (!found) return alert(document.body.dataset.saveFailed);
  const rows = rowsOf(found);
  if (!rows.length) return alert(empty);
  const name = `kotbo_absences_notes_staff_${new Date().toISOString().slice(0, 10)}`;
  if (button.dataset.exports === 'json') return download(`${name}.json`, 'application/json', JSON.stringify(found, null, 2));
  // The mark tells spreadsheets that it is UTF-8.
  download(`${name}.csv`, 'text/csv', `\ufeff${[JSON.parse(columns), ...rows].map((row) => row.map(cell).join(',')).join('\r\n')}`);
});
