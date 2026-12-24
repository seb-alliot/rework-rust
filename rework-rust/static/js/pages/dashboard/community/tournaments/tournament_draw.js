// A live draw: the page is read again at each name (`data-follows`, in
// milliseconds) and its content replaced; the whole part once the draw is over.
import { applyComputedStyles } from 'kotbo/styles';

/** After a reading that failed. */
const RETRY = 5000;
const part = () => document.querySelector('[data-follows]');
let timer;

function wait(delay) {
  clearTimeout(timer);
  timer = setTimeout(read, delay);
}

async function read() {
  const shown = part();
  // The member opened something else.
  if (!shown) return;
  const html = await fetch(location.href, { headers: { 'HX-Request': 'true' } }).then((response) => (response.ok ? response.text() : null)).catch(() => null);
  if (part() !== shown) return;
  if (html === null) return wait(RETRY);
  const next = new DOMParser().parseFromString(html, 'text/html').querySelector('[data-follows]');
  if (!next) return window.htmx.ajax('GET', location.href, { target: '#tournaments', swap: 'outerHTML show:none' });
  const { follows } = next.dataset;
  // What the member is writing stays.
  const isWriting = shown.contains(document.activeElement) && document.activeElement.matches('input, select, textarea');
  if (!isWriting && !document.querySelector('dialog[open]')) {
    shown.replaceChildren(...document.importNode(next, true).childNodes);
    applyComputedStyles(shown);
    for (const type of ['kotbo:drawn', 'kotbo:added']) shown.dispatchEvent(new Event(type, { bubbles: true }));
  }
  wait(Number(follows));
}

function follow() {
  const shown = part();
  if (shown) wait(Number(shown.dataset.follows));
}
follow();
document.addEventListener('kotbo:replaced', follow);
