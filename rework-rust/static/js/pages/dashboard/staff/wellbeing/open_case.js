// A case of the cell, opened: the bot writes down each opening, so its content
// is asked one case at a time, when the member picks it. It leaves the page
// after five idle minutes, and stays out of sight while the page is kept
// discreet, for a shared screen. Its forms go out by htmx: the server then says
// what changed (`wb:case-…`), and the case is read again.
import { notices } from 'kotbo/notices';
import { caseOf, cases, redraw, refresh, remove, shownCases, showsBin } from './case_list.js';
import { shownTab } from './shown_tab.js';

const IDLE_BEFORE_LOCK = 5 * 60 * 1000;
const IDLE_CHECKED_EVERY = 15_000;
const DISCREET = 'kotbo:wellbeing:discreet';
const SHORTCUTS = { j: 'next', k: 'previous', d: 'discreet', n: 'note' };

export const pane = document.getElementById('wb-file');
export const shown = pane.querySelector('[data-when="open"]');
const both = document.getElementById('wb-cases');
const list = document.getElementById('wb-list');
const closing = document.getElementById('wb-close-case');
const { api, asked } = list.dataset;
export const text = pane.dataset;

let opened = null;
let isLocked = false;
let isRevealed = false;
let lastActivity = Date.now();
let isDiscreet = true;
try {
  isDiscreet = localStorage.getItem(DISCREET) !== 'off';
} catch { /* No storage: discreet, as on a first visit. */ }

const file = () => shown.querySelector('[data-file]');
const show = (state) => {
  for (const part of pane.querySelectorAll('[data-when]')) part.hidden = part.dataset.when !== state;
};
export const tellWhy = (error, otherwise) => notices.error((typeof error.reason === 'string' && error.reason) || otherwise);

/** Whether what the members wrote stays out of sight: the page is kept discreet, and nobody asked to see. */
export const keepsHidden = () => isDiscreet && !isRevealed;

/** What the case holds is shown unless the page is kept discreet. */
function hold() {
  const isHidden = keepsHidden();
  for (const held of shown.querySelectorAll('[data-held]')) {
    held.querySelector('[data-kept-hidden]').hidden = !isHidden;
    held.querySelector('[data-content]')?.remove();
    if (isHidden) continue;
    const content = document.createElement('div');
    content.dataset.content = '';
    content.append(held.querySelector('template').content.cloneNode(true));
    held.append(content);
  }
  const toggle = shown.querySelector('[data-discreet]');
  if (toggle) toggle.checked = isDiscreet;
  // The forms are written as text until htmx knows them.
  shown.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
  pane.dispatchEvent(new CustomEvent('wb:case-drawn'));
  pane.dispatchEvent(new CustomEvent('wb:discretion'));
}

/** The other cases about the same member of the server. */
function link() {
  const linked = shown.querySelector('[data-linked]');
  const subject = caseOf(opened)?.dataset.subject;
  const others = subject ? cases().filter((row) => row.dataset.case !== opened && row.dataset.subject === subject) : [];
  linked.hidden = !others.length;
  linked.querySelector('[data-linked-title]').textContent = linked.dataset.title.replace('{count}', others.length);
  linked.querySelector('[data-linked-cases]').replaceChildren(...others.map((row) => {
    const button = Object.assign(document.createElement('button'), { type: 'button', className: 'wb-linked__case' });
    button.dataset.opensCase = row.dataset.case;
    button.append(row.querySelector('.wb-case__title').textContent, ' ', row.querySelector('[data-status-badge]').firstElementChild.cloneNode(true));
    return button;
  }));
}

function dress() {
  const about = shown.querySelector('[data-if-subject-in-cell]');
  about.hidden = !('subjectInCell' in (caseOf(opened)?.dataset ?? {}));
  link();
  hold();
}

function mark() {
  for (const row of cases()) {
    if (row.dataset.case === opened) row.setAttribute('aria-current', 'true');
    else row.removeAttribute('aria-current');
  }
  pane.dispatchEvent(new CustomEvent('wb:case-picked'));
}

/** Shows one of the parts of the case, as its tabs do, the focus left where it is. */
export function showPart(id) {
  for (const tab of shown.querySelectorAll('[role="tab"]')) {
    const isPicked = tab.id === id;
    tab.setAttribute('aria-selected', String(isPicked));
    tab.tabIndex = isPicked ? 0 : -1;
    document.getElementById(tab.getAttribute('aria-controls')).hidden = !isPicked;
  }
}

/** The bot asks the member to sign in again: nothing of the cases stays. */
export function askToSignIn() {
  shown.replaceChildren();
  both.dataset.signIn = '';
  show('sign-in');
}

/** Asks the server for the case, which asks the bot: the opening is written down. */
async function read(id) {
  let answer;
  try {
    const response = await fetch(`${location.pathname}?${new URLSearchParams({ part: 'case', open: id })}`);
    answer = response.ok && await response.text();
  } catch { /* Said below. */ }
  if (opened !== id || isLocked) return;
  const read = document.createElement('template');
  // Written by the page's own server.
  if (answer) read.innerHTML = answer;
  if (read.content.querySelector('[data-sign-in-again]')) return void askToSignIn();
  const fresh = read.content.querySelector('[data-file]');
  if (!fresh) {
    notices.error(text.loadFailed);
    return;
  }
  const row = read.content.querySelector('template[data-row]')?.content.firstElementChild;
  // Read again after a write, the case stays on the part the member was on.
  const part = shown.querySelector('[role="tab"][aria-selected="true"]')?.id;
  shown.replaceChildren(fresh);
  if (part) showPart(part);
  redraw(id, row);
  dress();
  show('open');
}

export function open(id, isShown = false) {
  if (id === opened && file()) return;
  opened = id;
  isLocked = false;
  lastActivity = Date.now();
  isRevealed = isShown;
  shown.replaceChildren();
  mark();
  show('waits');
  read(id);
}

/** No case is opened any more. */
export function leave() {
  opened = null;
  shown.replaceChildren();
  mark();
  delete both.dataset.shows;
  show('none');
}

/** The case leaves the page, until the member asks for it again. */
function lock() {
  if (!opened || isLocked) return;
  isLocked = true;
  isRevealed = false;
  shown.replaceChildren();
  show('locked');
  pane.dispatchEvent(new CustomEvent('wb:discretion'));
}

function unlock() {
  isLocked = false;
  lastActivity = Date.now();
  show('waits');
  read(opened);
}

function setDiscreet(value) {
  isDiscreet = value;
  try {
    localStorage.setItem(DISCREET, value ? 'on' : 'off');
  } catch { /* Kept for this visit only. */ }
  if (file()) hold();
  else pane.dispatchEvent(new CustomEvent('wb:discretion'));
}

/** Reads the case opened again, after what changed it. */
export const readAgain = () => read(opened);

/** The address of the case opened, on the bot. */
export const address = () => `${api}/cases/${encodeURIComponent(opened)}`;

/** The case opened, if any. */
export const openedCase = () => opened;

/** Closing asks why first; leaving the question changes nothing. `address`: that of the case. */
export function askWhyClosed(address) {
  pickReason(closing.querySelector('[data-reason="RESOLVED"]'));
  closing.querySelector('[type="submit"]').setAttribute('formaction', `${address}/change`);
  closing.showModal();
}

function pickReason(picked) {
  for (const reason of closing.querySelectorAll('[data-reason]')) reason.setAttribute('aria-pressed', String(reason === picked));
  closing.querySelector('[name="closedReason"]').value = picked.dataset.reason;
}
closing?.addEventListener('htmx:beforeRequest', () => closing.close());

const STEPS = {
  reveal() {
    isRevealed = true;
    hold();
  },
  unlock,
  back() {
    delete both.dataset.shows;
  },
  'ask-why-closed': () => askWhyClosed(file().dataset.here),
};

document.addEventListener('click', ({ target }) => {
  const row = target.closest('#wb-rows [data-case]');
  if (row) {
    open(row.dataset.case);
    both.dataset.shows = 'file';
    return;
  }
  const linked = target.closest('[data-opens-case]');
  if (linked) return void open(linked.dataset.opensCase);
  const reason = target.closest('#wb-close-case [data-reason]');
  if (reason) return void pickReason(reason);
  const step = target.closest('#wb-file [data-does]');
  if (step) STEPS[step.dataset.does]?.();
});

pane.addEventListener('change', ({ target }) => {
  if (target.matches('[data-discreet]')) setDiscreet(target.checked);
});

document.addEventListener('wb:case-removed', ({ detail: { id } }) => {
  remove(id);
  if (id === opened) leave();
});

// A case created, or put back from the bin: the page shows what the server does. Who
// has just written one still reads it.
document.addEventListener('wb:case-added', async ({ detail }) => {
  if (!await refresh()) return;
  if (!caseOf(detail.id)) return void notices.error(text.hiddenCase);
  document.getElementById('tab-cases')?.click();
  open(detail.id, 'fromSignal' in detail);
  both.dataset.shows = 'file';
});

// j and k: the next case and the one before; n: a new note; d: discreet or not.
document.addEventListener('keydown', (event) => {
  const { target, key } = event;
  const isTyping = target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);
  const action = SHORTCUTS[key];
  if (!action || isTyping || event.ctrlKey || event.metaKey || event.altKey) return;
  if (shownTab() !== 'cases' || isLocked || 'signIn' in both.dataset || document.querySelector('dialog[open]')) return;
  if (action === 'discreet') {
    setDiscreet(!isDiscreet);
  } else if (action === 'note') {
    // Writing a note shows nothing of the case: it stays possible while discreet.
    if (!file()) return;
    pane.dispatchEvent(new CustomEvent('wb:note-asked'));
  } else {
    if (showsBin()) return;
    const around = shownCases();
    const at = around.findIndex((row) => row.dataset.case === opened);
    // From no case, the first one whichever way.
    const next = at < 0 ? around[0] : around[at + (action === 'next' ? 1 : -1)];
    if (next) open(next.dataset.case);
  }
  event.preventDefault();
});

for (const type of ['pointerdown', 'pointermove', 'keydown', 'scroll']) {
  window.addEventListener(type, () => { lastActivity = Date.now(); }, { passive: true });
}
document.addEventListener('visibilitychange', () => {
  if (document.hidden && isDiscreet) lock();
});
setInterval(() => {
  if (!isLocked && Date.now() - lastActivity > IDLE_BEFORE_LOCK) lock();
}, IDLE_CHECKED_EVERY);

// A link leads to a case, read once: loading the page again doesn't come back
// to it. Otherwise the first case followed opens, on the tab of the cases only,
// since opening one is written down.
if (new URLSearchParams(location.search).has('case')) history.replaceState(history.state, '', location.pathname);
if (asked) {
  open(asked);
} else if (shownTab() === 'cases') {
  const first = cases().find((row) => ['OPEN', 'MONITORING'].includes(row.dataset.status)) ?? cases()[0];
  if (first) open(first.dataset.case);
}
