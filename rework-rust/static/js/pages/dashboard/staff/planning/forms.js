// The forms of the planning, in its dialogs and in its bubble: what they check
// before they are sent, and what stays written from one to another.
import { instantIn } from 'kotbo/zoned-time';

const MINUTE = 60_000;
/** A meeting begun this long before may still be under way. */
const LONGEST_MEETING = 6 * 60 * MINUTE;
const PATIENCE = 300;
const DRAFT_KEY = 'kotbo.planning.draft';

const { lang } = document.documentElement;

// Times are handled as they are written, whatever the zone.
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
  if (!line || !form.dataset.planForm) return;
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

/** Members picked one by one. */
function pickMembers(picked) {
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

/** Starts the forms of `root`. */
export function prepareForms(root) {
  for (const form of root.querySelectorAll('[data-plan-form]')) {
    followDates(form);
    repeat(form);
    sayWhoIsBusy(form);
  }
  for (const select of root.querySelectorAll('[data-plan-zones]')) {
    const zones = Intl.supportedValuesOf?.('timeZone') ?? [];
    select.append(...zones.filter((zone) => zone !== select.dataset.planZones).map((zone) => new Option(zone.replaceAll('_', ' '), zone)));
  }
  root.querySelectorAll('[data-plan-members]').forEach(pickMembers);
}

const keptIn = (root) => [...root.querySelectorAll('[data-kept]')];

/** What stays written when `root` shows another form: `{"title": "…"}`. */
export const draftOf = (root) => Object.fromEntries(keptIn(root).map((field) => [field.dataset.kept, field.value]));

export function fillDraft(root, draft) {
  for (const field of keptIn(root)) field.value ||= draft[field.dataset.kept] ?? '';
}

/** `address`, a form, opened at the times `root` holds. */
export function withDates(address, root) {
  const url = new URL(address, location.href);
  for (const [name, field] of [['at', '[data-starts]'], ['until', '[data-ends]']]) {
    const value = root.querySelector(field)?.value;
    if (value) url.searchParams.set(name, value);
  }
  return url.href;
}

/** For the form the next page opens with. */
export const saveDraft = (draft) => sessionStorage.setItem(DRAFT_KEY, JSON.stringify(draft));

export function takeDraft() {
  const draft = JSON.parse(sessionStorage.getItem(DRAFT_KEY) ?? '{}');
  sessionStorage.removeItem(DRAFT_KEY);
  return draft;
}
