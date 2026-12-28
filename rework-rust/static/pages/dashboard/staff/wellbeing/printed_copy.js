// The copy of a case to print, in a window of its own. The server draws it
// (`wellbeing_printed_copy.html`) and the bot writes the printing down.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { askToSignIn, pane, readAgain, text } from './open_case.js';

/** Printed once it looks as it should, or as it is if the style never comes. */
function print(copy, { dataset, content }) {
  const page = copy.document;
  page.title = dataset.printedTitle;
  page.body.append(page.importNode(content, true));
  const style = page.createElement('link');
  const send = () => {
    copy.focus();
    copy.print();
  };
  style.rel = 'stylesheet';
  style.href = new URL(dataset.printedCss, location.href).href;
  style.addEventListener('load', send, { once: true });
  style.addEventListener('error', send, { once: true });
  page.head.append(style);
}

onPage('#wb-case-print', (form, signal) => {
  const drawn = document.getElementById('wb-printed');
  let copy = null;

  // Opened before the bot is asked: a browser blocks a window opened after a wait.
  pane.addEventListener('submit', (event) => {
    if (event.target !== form) return;
    copy = window.open('', '_blank');
    if (copy) return;
    event.preventDefault();
    event.stopPropagation();
    notices.error(text.printBlocked);
  }, { capture: true, signal });

  drawn.addEventListener('htmx:afterSwap', () => {
    const printed = drawn.querySelector('template');
    drawn.replaceChildren();
    if (!printed || !copy) return;
    print(copy, printed);
    copy = null;
    // The printing is in its history now.
    readAgain();
  }, { signal });

  // Refused, or never answered: nothing to print.
  const close = () => {
    copy?.close();
    copy = null;
  };
  for (const type of ['htmx:responseError', 'htmx:sendError']) form.addEventListener(type, close, { signal });
  signal.addEventListener('abort', close, { once: true });
  form.addEventListener('wb:sign-in-again', () => {
    close();
    askToSignIn();
  }, { signal });
});
