// Parts of the page that change without opening it again:
//   <div id="…" data-live-part="suggestions_updated">
//        read again when the server says it changed for one of these reasons, after
//        what is written from it or from a `data-changes-parts`, a dialog being
//        closed then, and when one of its links leads to the same page: its filters
//        are such links. Written with `data-kept`, it leaves the one there as it is:
//        what the page said of the last change
//   <form hx-post="…" hx-swap="none" data-answers-parts>
//        its answer is the page as it is now: the parts that changed take their place.
//        `data-closes-saved`: the window it is in closes then; `data-clears-saved`: its
//        fields are as when the page was opened
//   <form data-in-place>              the same for a form of filters in it
//   <a data-more>                     in it: adds the next items to those of its
//                                     `[data-items]`, and leaves the address alone
//   <form data-version="…">           settings: the page opens again when their
//                                     version changed, unless they are under edit
// `kotbo:replaced`, then `kotbo:added`, are sent from each new part: the
// fields in it are dressed as those of a row added.
import { isEdited } from 'kotbo/actions';
import { followChanges } from 'kotbo/live';
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { read } from 'kotbo/read';
import { dress, openAgain, openPage } from 'kotbo/show';
import { applyComputedStyles } from 'kotbo/styles';

const RETRY = 5000;
const PARTS = '[data-live-part]';
let turn = 0;
let retry;

/** Something is open or typed in, which a new part would close. */
const isBusy = () => Boolean(document.querySelector('dialog[open], [popover]:popover-open')
  || document.activeElement?.matches(`${PARTS} :is(input, select, textarea)`));

/** A part as the server wrote it: the scripts change it once it is shown. */
const written = new WeakMap();

function put(content) {
  for (const part of document.querySelectorAll(PARTS)) {
    const fresh = content.getElementById(part.id);
    if (!fresh || 'kept' in fresh.dataset) continue;
    // Left as it is when nothing changed, with the items added to it.
    if (written.get(part) === fresh.innerHTML) continue;
    written.set(fresh, fresh.innerHTML);
    const { id } = document.activeElement?.closest(PARTS) === part ? document.activeElement : {};
    part.replaceWith(fresh);
    dress(fresh);
    if (id) document.getElementById(id)?.focus();
  }
}

const setBusy = (isOn) => {
  for (const part of document.querySelectorAll(PARTS)) {
    if (isOn) part.setAttribute('aria-busy', 'true');
    else part.removeAttribute('aria-busy');
  }
};

/** Shows the parts as they are at `address`, which becomes the one of the page unless it
    `keepsAddress`: those of a window over it. */
export async function show(address = location.href, { isAsked = true, keepsAddress = false } = {}) {
  const now = ++turn;
  if (isAsked) setBusy(true);
  try {
    const content = await read(address, { as: 'page' });
    if (now !== turn) return;
    const settings = document.querySelector('form[data-version]');
    const version = settings && content.querySelector('form[data-version]')?.dataset.version;
    if (version && version !== settings.dataset.version && !isEdited(settings) && !isBusy()) return openAgain();
    if (!keepsAddress && new URL(address, location.href).href !== location.href) history.replaceState(null, '', address);
    put(content);
  } catch {
    // What the member asked for opens the usual way; the rest can wait.
    if (isAsked && now === turn) openPage(address);
  } finally {
    if (now === turn) setBusy(false);
  }
}

function follow() {
  clearTimeout(retry);
  if (isBusy()) retry = setTimeout(follow, RETRY);
  else show(location.href, { isAsked: false });
}

async function addMore(link) {
  const part = link.closest(PARTS);
  const now = ++turn;
  link.setAttribute('aria-busy', 'true');
  try {
    const next = (await read(link.href, { as: 'page' })).getElementById(part.id);
    if (now !== turn) return;
    const added = [...next.querySelector('[data-items]').children];
    part.querySelector('[data-items]').append(...added);
    const more = next.querySelector('[data-more]');
    if (more) link.replaceWith(more);
    else link.remove();
    applyComputedStyles(part);
    added[0]?.querySelector('a, button')?.focus({ preventScroll: true });
  } catch {
    link.removeAttribute('aria-busy');
    notices.error(document.body.dataset.saveFailed);
  }
}

document.addEventListener('click', (event) => {
  const link = event.target.closest(`${PARTS} a[href]`);
  // `hx-boost`: htmx already asked for it.
  if (event.defaultPrevented) return;
  if (!link || link.target || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const url = new URL(link.href);
  if (url.origin !== location.origin || url.pathname !== location.pathname) return;
  event.preventDefault();
  if (link.dataset.more !== undefined) addMore(link);
  else show(link.href);
});

document.addEventListener('submit', (event) => {
  const form = event.target;
  if (!form.matches('form[data-in-place]')) return;
  event.preventDefault();
  const values = [...new FormData(form)].filter(([, value]) => value);
  document.activeElement?.blur();
  show(values.length ? `${form.action}?${new URLSearchParams(values)}` : form.action);
});

document.addEventListener('kotbo:written', (event) => {
  const around = event.target.closest?.('[data-changes-parts]');
  if (!around && !event.target.closest?.(PARTS)) return;
  event.preventDefault();
  around?.close?.();
  show(location.href, { isAsked: false });
});

// Refused, the page stays as it is: `swapped_forms.js` says why.
document.addEventListener('htmx:beforeSwap', ({ detail }) => {
  const { elt } = detail.requestConfig;
  if (!detail.shouldSwap || !elt.matches('[data-answers-parts]')) return;
  detail.shouldSwap = false;
  // What was being read is older.
  turn += 1;
  setBusy(false);
  const address = detail.xhr.getResponseHeader('HX-Replace-Url');
  if (address) history.replaceState(null, '', address);
  if (elt.matches('[data-closes-saved]')) elt.closest('dialog').close();
  if (elt.matches('[data-clears-saved]')) elt.reset();
  put(new DOMParser().parseFromString(detail.serverResponse, 'text/html'));
});

onPage(PARTS, (_, signal) => {
  const reasons = new Set([...document.querySelectorAll(PARTS)].flatMap(({ dataset }) => dataset.livePart.split(' ')).filter(Boolean));
  if (reasons.size) followChanges([...reasons], follow, { signal });
  signal.addEventListener('abort', () => {
    clearTimeout(retry);
    turn += 1;
  }, { once: true });
});
