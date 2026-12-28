// A live draw: the page is read again at each name (`data-follows`, in
// milliseconds) and its content replaced; the whole part once the draw is over.
import { read } from 'kotbo/read';
import { showPart } from 'kotbo/show';
import { applyComputedStyles } from 'kotbo/styles';

/** After a reading that failed. */
const RETRY = 5000;
const part = () => document.querySelector('[data-follows]');
let timer;

function wait(delay) {
  clearTimeout(timer);
  timer = setTimeout(readAgain, delay);
}

async function readAgain() {
  const shown = part();
  // The member opened something else.
  if (!shown) return;
  let next;
  try {
    next = (await read(location.href, { as: 'page', headers: { 'HX-Request': 'true' } })).querySelector('[data-follows]');
  } catch ({ isElsewhere }) {
    // Signed out meanwhile, the page is opened again below.
    if (!isElsewhere) return part() === shown ? wait(RETRY) : undefined;
  }
  if (part() !== shown) return;
  if (!next) return showPart(location.href, '#tournaments');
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
