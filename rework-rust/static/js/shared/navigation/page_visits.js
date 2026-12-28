// The life of a page shown in the place of another one by `show_part.js`: the browser
// doesn't load it, so the scripts already there have to stop, then to start again.
//   kotbo:leaves   on the document, before the page goes
//   kotbo:shown    once the next one is there, with `{ how, ms }`: `link`, `history` or
//                  `reload`, and the time it took
let visit = new AbortController();
let cameFrom = document.referrer;
const starters = [];

/** Aborted when the page is left. */
export const visitSignal = () => visit.signal;

/** The address of the page before; empty when there is none. */
export const pageBefore = () => cameFrom;

function run({ selector, start }) {
  const part = document.querySelector(selector);
  if (part) start(part, visit.signal);
}

/**
 * Calls `start(part, signal)` for each page that has `selector`, now and at each visit.
 * What it listens to outside of the page, and its timers, stop with `signal`. A part
 * drawn again without the page isn't a visit: `kotbo:added` tells of it.
 */
export function onPage(selector, start) {
  const starter = { selector, start };
  starters.push(starter);
  run(starter);
}

/**
 * Calls `start(part)` for each `selector` of the page, now and each time one is added or
 * drawn again, with its page or alone.
 */
export function onPart(selector, start) {
  const startAll = (within) => {
    if (within !== document && within.matches(selector)) start(within);
    within.querySelectorAll(selector).forEach((part) => start(part));
  };
  startAll(document);
  document.addEventListener('kotbo:added', ({ target }) => startAll(target));
}

/** Calls `tick` every `ms`, until `signal`. */
export function every(ms, tick, signal) {
  const timer = setInterval(tick, ms);
  signal.addEventListener('abort', () => clearInterval(timer), { once: true });
}

export function leavePage(address) {
  document.dispatchEvent(new Event('kotbo:leaves'));
  cameFrom = address;
  visit.abort();
  visit = new AbortController();
}

export function startPage(detail) {
  for (const starter of starters) {
    try {
      run(starter);
    } catch (error) {
      // The scripts of a page fail one by one, as those the browser loads.
      reportError(error);
    }
  }
  document.dispatchEvent(new CustomEvent('kotbo:shown', { detail }));
}
