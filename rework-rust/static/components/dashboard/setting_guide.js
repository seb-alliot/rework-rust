// « Me guider » (`setting_guide.html`): the page of a step opens on its setting, framed,
// with what to do beside it.
//   <a href="…" data-guides="logs" data-guide-title="…" data-guide-body="…">
//   [data-guide-blocker]   shown first: the setting only comes once it is gone. `plan`
//                          for a module the plan doesn't have, `module-off` otherwise
// The first click in the page ends it: an open list is never left in the dark.
import { notices } from 'kotbo/notices';
import { openPage } from 'kotbo/show';

/** The setting of each step, and the part of its page that holds it. */
const SETTINGS = {
  logs: { at: '#log-channels > form:first-child' },
  'moderator-role': { at: '.sc-settings .field:has([name="moderatorRoleId"])' },
  'sanction-alerts': { at: '.sc-settings .field:has([name="sanctionAlertChannelId"])' },
  regulation: { at: '.regulation-publication__channel' },
  security: { at: '#protection-levels' },
  tickets: { at: '#ticket-config [data-section="channels"]', part: '?section=channels' },
  'ticket-quotas': { at: '#ticket-config [data-section="quotas"]', part: '?section=quotas' },
  welcome: { at: '#welcome-message-form' },
};
const KEY = 'kotbo_setting_guide';
/** Time to turn a module on and come back. */
const KEPT_MS = 10 * 60_000;
const FIND_MS = 10_000;
const PADDING = 6;
const GAP = 12;
const MARGIN = 16;

const ring = document.querySelector('[data-guide-ring]');
const bubble = document.querySelector('[data-guide-bubble]');
const say = (name, words) => { bubble.querySelector(`[data-guide-${name}]`).textContent = words; };

let asked = null;
let found = null;
let searchedSince = 0;
let frame = 0;

function stop() {
  cancelAnimationFrame(frame);
  asked = null;
  found = null;
  ring.hidden = true;
  bubble.hidden = true;
}

function locate() {
  const blocker = document.querySelector('[data-guide-blocker]');
  const element = blocker ?? document.querySelector(SETTINGS[asked.step].at);
  return element?.getClientRects().length ? { element, blocker: blocker?.dataset.guideBlocker } : null;
}

function showFound() {
  const texts = bubble.dataset;
  ring.hidden = false;
  bubble.hidden = false;
  const { title, body } = {
    plan: { title: texts.planTitle, body: texts.planBody },
    'module-off': { title: texts.offTitle, body: texts.offBody },
  }[found.blocker] ?? asked;
  say('eyebrow', found.blocker ? texts.first : texts.usual);
  say('title', title);
  say('body', body);
  const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches;
  found.element.scrollIntoView({ behavior: isStill ? 'auto' : 'smooth', block: 'center' });
}

const put = (element, sides) => {
  for (const [side, size] of Object.entries(sides)) element.style[side] = `${size}px`;
};

function place() {
  const box = found.element.getBoundingClientRect();
  const [top, left] = [box.top - PADDING, box.left - PADDING];
  put(ring, { top, left, width: box.width + PADDING * 2, height: box.height + PADDING * 2 });
  const { clientWidth, clientHeight } = document.documentElement;
  const { offsetWidth, offsetHeight } = bubble;
  const lowest = clientHeight - MARGIN - offsetHeight;
  const below = box.bottom + PADDING + GAP;
  const above = top - GAP - offsetHeight;
  const beside = below <= lowest ? below : above >= MARGIN ? above : lowest;
  put(bubble, { top: Math.max(MARGIN, beside), left: Math.max(MARGIN, Math.min(left, clientWidth - offsetWidth - MARGIN)) });
}

function follow() {
  const next = locate();
  if (next && next.element !== found?.element) {
    found = next;
    showFound();
  } else if (!next && found) {
    // Drawn again by a save: looked for anew.
    found = null;
    ring.hidden = true;
    bubble.hidden = true;
    searchedSince = Date.now();
  }
  if (found) place();
  else if (Date.now() - searchedSince > FIND_MS) {
    notices.info(bubble.dataset.notFound);
    stop();
    return;
  }
  frame = requestAnimationFrame(follow);
}

const keep = (request) => sessionStorage.setItem(KEY, JSON.stringify(request));

/** What the page before asked for, if it is about this one. */
function resume() {
  const request = JSON.parse(sessionStorage.getItem(KEY));
  if (!request) return;
  const isHere = location.pathname === request.path || location.pathname.startsWith(`${request.path}/`);
  const isOld = Date.now() - request.askedAt > KEPT_MS;
  if (isHere || isOld || !request.waits) sessionStorage.removeItem(KEY);
  if (!isHere || isOld) return;
  asked = request;
  searchedSince = Date.now();
  follow();
}

document.addEventListener('click', (event) => {
  if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  const link = event.target.closest('a[data-guides]');
  const setting = SETTINGS[link?.dataset.guides];
  if (!setting) return;
  event.preventDefault();
  const { guides: step, guideTitle: title, guideBody: body } = link.dataset;
  keep({ step, title, body, path: link.pathname, askedAt: Date.now(), waits: false });
  openPage(link.pathname + (setting.part ?? link.search));
});

addEventListener('pointerdown', ({ target }) => {
  if (!found || bubble.contains(target)) return;
  // It leads to where the module is turned on: the guide goes on after.
  if (found.blocker && found.element.contains(target)) {
    keep({ ...asked, waits: true });
    return;
  }
  stop();
}, { capture: true });
addEventListener('keydown', ({ key }) => { if (found && key === 'Escape') stop(); });
addEventListener('pagehide', stop);
document.addEventListener('kotbo:leaves', stop);
document.addEventListener('kotbo:shown', resume);
bubble.querySelector('[data-ends-guide]').addEventListener('click', stop);

resume();
