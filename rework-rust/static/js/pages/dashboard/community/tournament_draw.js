// A live draw: the page is read again at each name (`data-follows`, in
// milliseconds) and its content replaced; the whole page once the draw is over.
import { applyComputedStyles } from 'kotbo/styles';

/** After a reading that failed. */
const RETRY = 5000;
const part = () => document.querySelector('[data-follows]');

function wait(delay) {
  setTimeout(read, delay);
}

async function read() {
  const html = await fetch(location.href).then((response) => (response.ok ? response.text() : null)).catch(() => null);
  if (html === null) return wait(RETRY);
  const next = new DOMParser().parseFromString(html, 'text/html').querySelector('[data-follows]');
  if (!next) return location.reload();
  const shown = part();
  const { follows } = next.dataset;
  // What the member is writing stays.
  const isWriting = shown.contains(document.activeElement) && document.activeElement.matches('input, select, textarea');
  if (!isWriting && !document.querySelector('dialog[open]')) {
    shown.replaceChildren(...document.importNode(next, true).childNodes);
    applyComputedStyles(shown);
    shown.dispatchEvent(new Event('kotbo:drawn', { bubbles: true }));
  }
  wait(Number(follows));
}

wait(Number(part().dataset.follows));
