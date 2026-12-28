// The next meeting without an answer, over the planning, and what puts it off.
import { every, onPage } from 'kotbo/page';
import { sendForm } from 'kotbo/planning-forms';
import { runLater } from 'kotbo/undo';

const MINUTE = 60_000;
const LATER_KEY = 'kotbo.planning.snoozed';

const { lang } = document.documentElement;

export function stored(storage, key) {
  try {
    return JSON.parse(storage.getItem(key)) ?? {};
  } catch {
    return {};
  }
}

/** `18:30`, with its day when it isn't today. */
function momentOf(at, zone) {
  const day = (date) => new Intl.DateTimeFormat('en-CA', { timeZone: zone }).format(date);
  const isToday = day(at) === day(Date.now());
  const shown = isToday ? {} : { weekday: 'short', day: 'numeric', month: 'short' };
  return new Intl.DateTimeFormat(lang, { ...shown, hour: '2-digit', minute: '2-digit', timeZone: zone }).format(at);
}

const inviteOf = () => document.querySelector('[data-plan-invite]');
/** Unless it was put off. */
export function showInvite() {
  const invite = inviteOf();
  if (!invite) return;
  const now = Date.now();
  invite.hidden = now >= Date.parse(invite.dataset.starts) || (stored(localStorage, LATER_KEY)[invite.dataset.planInvite] ?? 0) > now;
}
onPage('#plan', (_, signal) => every(MINUTE / 2, showInvite, signal));

/** `later`: how many minutes from now, or `before` for a quarter of an hour before it. */
export function putOff(later, zone) {
  const { planInvite: id, starts, laterText } = inviteOf().dataset;
  const reminders = document.getElementById('plan-reminds').getAttribute('hx-post');
  const startsAt = Date.parse(starts);
  const now = Date.now();
  const wanted = later === 'before' ? startsAt - 15 * MINUTE : now + Number(later) * MINUTE;
  // Never once it has begun.
  const at = Math.max(now + MINUTE, Math.min(wanted, startsAt - MINUTE));
  const waiting = Object.entries(stored(localStorage, LATER_KEY)).filter(([, until]) => until > now);
  const keep = (until) => {
    localStorage.setItem(LATER_KEY, JSON.stringify(Object.fromEntries([...waiting, ...until])));
    showInvite();
  };
  runLater({
    text: laterText.replace('{time}', momentOf(at, zone)),
    apply: () => keep([[id, at]]),
    async commit() {
      if (!await sendForm('plan-reminds', reminders, { targetTime: new Date(at).toISOString() })) throw new Error(reminders);
    },
    revert: () => keep([]),
  });
}
