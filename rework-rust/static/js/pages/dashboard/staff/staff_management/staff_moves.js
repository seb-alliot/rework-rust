// The moves of the staff: a grade to another weight or pole, a pole to another place,
// a member to another grade. The server writes them (`moves.rs`), then draws the page
// again. Used by `roles_tab.js`, `org_chart.js` and `org_canvas.js`.

/**
 * Asks for a move. `what`: `grades`, `poles` or `members`. `to`: `before`, the one it
 * goes before; `pole`, where it goes, a parent for a pole; `from` and `grade` for a member.
 */
export function move(what, id, to) {
  const form = document.getElementById('staff-move');
  const button = form.querySelector('button');
  for (const name of ['before', 'pole', 'from', 'grade']) form.elements[name].value = to[name] ?? '';
  button.setAttribute('formaction', `${form.getAttribute('hx-post')}/${what}/${encodeURIComponent(id)}/move`);
  button.click();
}

// What could not be sent is shown where it was.
document.addEventListener('htmx:afterRequest', ({ target, detail }) => {
  if (target.id !== 'staff-move' || detail.successful) return;
  const part = document.getElementById('staff');
  window.htmx.ajax('GET', location.href, { source: part, target: part, swap: 'outerHTML show:none' });
});

const byOrder = (left, right) => left.sort - right.sort || left.name.localeCompare(right.name);

/** False if `parent` is the pole itself or one of its own. */
export function canAttach(poles, id, parent) {
  const seen = new Set();
  for (let cursor = parent; cursor && !seen.has(cursor);) {
    if (cursor === id) return false;
    seen.add(cursor);
    cursor = poles.find((pole) => pole.id === cursor)?.parent ?? null;
  }
  return true;
}

/** The poles under `parent`, in the order shown. */
export const siblingsOf = (poles, parent) => poles.filter((pole) => (pole.parent ?? null) === parent).sort(byOrder).map((pole) => pole.id);
