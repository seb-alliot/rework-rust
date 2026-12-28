// The copy of a case to print, in a window of its own: each page carries the
// name of who printed it and when, and the bot writes the printing down. Built
// element by element: nothing a member wrote is read as HTML.
import { labeled } from 'kotbo/labeled';

const MARKS = 12;

/**
 * `copy`: the window, opened before the bot was asked since a browser blocks
 * one opened after a wait. `printed`: `{title, under, summary, notes, tasks,
 * documents, by}`, `notes` as `{by, content}`, `tasks` as `{label, isDone}`,
 * `documents` as `{label, url}`. `mark`: written across each page. `titles`:
 * the headings, by part.
 */
export function print(copy, printed, mark, titles, stylesheet) {
  const page = copy.document;
  const add = (parent, tag, text, className) => {
    const element = page.createElement(tag);
    if (text !== undefined) element.textContent = text;
    if (className) element.className = className;
    parent.append(element);
    return element;
  };
  const part = (title, isHeld) => {
    if (isHeld) add(page.body, 'h2', title);
    return isHeld;
  };

  page.title = printed.title;
  const marks = add(page.body, 'div', undefined, 'mark');
  marks.setAttribute('aria-hidden', 'true');
  for (let each = 0; each < MARKS; each += 1) add(marks, 'span', mark);

  add(page.body, 'h1', printed.title);
  add(page.body, 'p', printed.under, 'meta');
  if (part(titles.summary, printed.summary)) add(page.body, 'p', printed.summary);
  if (part(titles.notes, printed.notes.length)) {
    for (const note of printed.notes) {
      const written = add(page.body, 'div', undefined, 'note');
      add(written, 'p', note.by, 'meta');
      add(written, 'p', note.content);
    }
  }
  if (part(titles.tasks, printed.tasks.length)) {
    const tasks = add(page.body, 'ul');
    for (const task of printed.tasks) add(tasks, 'li', `${task.isDone ? '[x]' : '[ ]'} ${task.label}`);
  }
  if (part(titles.documents, printed.documents.length)) {
    const documents = add(page.body, 'ul');
    for (const held of printed.documents) add(documents, 'li', labeled(held.label, held.url));
  }
  add(page.body, 'footer', printed.by);

  // Printed once it looks as it should, or as it is if the style never comes.
  const style = page.createElement('link');
  const send = () => {
    copy.focus();
    copy.print();
  };
  style.rel = 'stylesheet';
  style.href = new URL(stylesheet, location.href).href;
  style.addEventListener('load', send, { once: true });
  style.addEventListener('error', send, { once: true });
  page.head.append(style);
}
