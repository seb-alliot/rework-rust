// What the editor and the replay share of the page around them.
import { el, text } from './dom.js';

/** What to say of a request that was refused. */
export function reasonOf(error) {
  return error?.explained || error?.reason || text.wf_error;
}

/** Where the page's buttons go, made when the header has none. */
export function headerActions() {
  const header = document.querySelector('.page-header');
  let actions = header?.querySelector('.page-header__actions');
  if (header && !actions) {
    actions = el('div', { class: 'page-header__actions' });
    header.append(actions);
  }
  return actions ?? null;
}
