// What the bot will do of each kind of drop, with the settings as they are in
// the form: on with nothing to publish reads as blocked, not as on.
import { KINDS, blockerOf, enabledModes, fill, follow, form, isWaiting, savedOf, settingsOf, shownTab, stateOf, tabOf, whenDrawn } from './form_state.js';

let list;
let said;
const TONES = { on: 'badge--success', blocked: 'badge--warning' };
const MINUTE = 60 * 1000;
/** Closed drops it takes over a week to tell that half of them found nobody. */
const ADVISED_FROM = 5;
const UNCLAIMED_SHARE = 0.5;

function countdown(due, now) {
  const minutes = Math.max(1, Math.ceil((due - now) / MINUTE));
  const format = new Intl.RelativeTimeFormat(document.documentElement.lang, { numeric: 'always' });
  if (minutes < 60) return format.format(minutes, 'minute');
  const hours = Math.round(minutes / 60);
  return hours < 48 ? format.format(hours, 'hour') : format.format(Math.round(hours / 24), 'day');
}

function nextOf(kind, settings) {
  const { next } = savedOf(kind);
  // Just turned on: the bot plans it at its next round.
  if (!next) return said.unplanned;
  const [due, now] = [new Date(next), new Date()];
  if (due > now) return countdown(due, now);
  // Overdue: with the wait on, a quiet channel is what holds it back.
  return isWaiting(settings) ? said.waiting : said.soon;
}

function channelOf(kind, settings) {
  if (!settings.channelId) return said.usualChannel;
  return form.elements[`${kind}-channel`].selectedOptions[0]?.textContent.trim() || settings.channelId;
}

const modesOf = (settings) => enabledModes(settings).map((mode) => said[mode]).join(', ') || said.noMode;

function isAdvised(kind, settings) {
  const { closed, unclaimed } = savedOf(kind);
  return !isWaiting(settings) && closed >= ADVISED_FROM && unclaimed / closed >= UNCLAIMED_SHARE;
}

function draw() {
  const shown = shownTab();
  for (const kind of KINDS) {
    const row = list.querySelector(`[data-status-of="${kind}"]`);
    const settings = settingsOf(kind);
    const now = stateOf(kind, settings);
    const pill = row.querySelector('[data-state-said]');
    pill.textContent = said[now];
    pill.className = `badge ${TONES[now] ?? ''}`;
    row.querySelector('[data-shows-kind]').toggleAttribute('aria-current', shown === kind);

    // On the tab of a kind, the others only say their state.
    const isDetailed = shown === 'global' || shown === kind;
    const blocker = now === 'blocked' && blockerOf(kind, settings);
    const detail = row.querySelector('[data-detail]');
    detail.hidden = !isDetailed || now === 'off';
    detail.classList.toggle('drops-warning', Boolean(blocker));
    if (blocker) detail.textContent = blocker === 'MODULE_OFF' ? savedOf(kind).moduleOff : said[blocker];
    else if (now === 'on') detail.textContent = [fill(said.next, { when: nextOf(kind, settings) }), channelOf(kind, settings), modesOf(settings)].join(' · ');

    const advice = row.querySelector('[data-advice]');
    advice.hidden = !isDetailed || now !== 'on' || !isAdvised(kind, settings);
    if (!advice.hidden) advice.querySelector('p').textContent = fill(said.advice, savedOf(kind));
  }
}

function choose({ target }) {
  const row = target.closest('[data-status-of]');
  if (!row) return;
  const kind = row.dataset.statusOf;
  if (target.closest('[data-follows-advice]')) {
    // Turned on at its usual notch: it is only left to save.
    const toggle = form.elements[`${kind}-activity-on`];
    toggle.checked = true;
    toggle.dispatchEvent(new Event('change', { bubbles: true }));
  } else if (!target.closest('[data-shows-kind]')) return;
  tabOf(kind).click();
  list.closest('dialog')?.close();
}

// The countdown to the next drop doesn't stay still while the page is open.
setInterval(() => { if (list?.isConnected) draw(); }, 30 * 1000);

whenDrawn(() => {
  list = document.getElementById('drops-status');
  said = JSON.parse(list.dataset.said);
  list.addEventListener('click', choose);
  follow(draw);
});
