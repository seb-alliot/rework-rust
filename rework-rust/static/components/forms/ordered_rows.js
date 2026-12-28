// Rows the member puts in order, by dragging them or with their arrows; each
// move is saved at once.
//   <ol data-order="PUT /api/…" data-order-name="entrantIds">
//                                   what is written, under this name: the ids
//   <ol data-order-form="…">        instead: the id of the form that is sent, whose
//                                   fields are in the rows
//     <li data-id="…">              a row; `[data-rank]` in it is its number
//       <… draggable="true">        what it is dragged by
//       <button data-shifts="-1">   up; `1` is down
//       <… data-numbered="… {n}">   is read out with its number
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { openAgain } from 'kotbo/show';

/** The writes follow one another: the bot keeps the last order. */
let writing = Promise.resolve();

function saveOrder(list) {
  const rows = [...list.children];
  rows.forEach((row, index) => {
    row.querySelector('[data-rank]').textContent = index + 1;
    for (const part of row.querySelectorAll('[data-numbered]')) part.ariaLabel = part.dataset.numbered.replace('{n}', index + 1);
    row.querySelector('[data-shifts="-1"]').disabled = index === 0;
    row.querySelector('[data-shifts="1"]').disabled = index === rows.length - 1;
  });
  const { order, orderName, orderForm } = list.dataset;
  if (orderForm) {
    document.getElementById(orderForm).requestSubmit();
    return;
  }
  const body = { [orderName]: rows.map((row) => row.dataset.id) };
  writing = writing.then(() => send(...order.split(' ', 2), body)).catch(({ reason }) => {
    notices.error(typeof reason === 'string' ? reason : document.body.dataset.saveFailed);
    openAgain();
  });
}

function shift(row, to) {
  const list = row.parentElement;
  const rows = [...list.children];
  const from = rows.indexOf(row);
  if (to === from || !rows[to]) return;
  if (to < from) rows[to].before(row);
  else rows[to].after(row);
  saveOrder(list);
}

const rowOf = ({ target }) => target.closest?.(':is([data-order], [data-order-form]) > li');
const placeOf = (row) => [...row.parentElement.children].indexOf(row);

document.addEventListener('click', ({ target }) => {
  const button = target.closest(':is([data-order], [data-order-form]) [data-shifts]');
  if (!button) return;
  const row = button.closest('li');
  shift(row, placeOf(row) + Number(button.dataset.shifts));
  // At an end of the list, the arrow used is off.
  (button.disabled ? row.querySelector('[data-shifts]:enabled') : button)?.focus();
});

let dragged = null;
const mark = (row) => {
  document.querySelector(':is([data-order], [data-order-form]) > .is-target')?.classList.remove('is-target');
  if (row && row !== dragged) row.classList.add('is-target');
};
/** The row under the pointer, of the list of the one that is dragged. */
const targetOf = (event) => {
  const row = rowOf(event);
  return dragged && row?.parentElement === dragged.parentElement ? row : null;
};
document.addEventListener('dragstart', (event) => {
  const row = event.target.matches?.('[draggable="true"]') && rowOf(event);
  if (!row) return;
  dragged = row;
  dragged.classList.add('is-dragged');
  event.dataTransfer.effectAllowed = 'move';
  event.dataTransfer.setData('text/plain', dragged.dataset.name ?? '');
  event.dataTransfer.setDragImage(dragged, 0, 0);
});
document.addEventListener('dragover', (event) => {
  const row = targetOf(event);
  if (!row) return;
  event.preventDefault();
  mark(row);
});
document.addEventListener('drop', (event) => {
  const row = targetOf(event);
  if (!row) return;
  event.preventDefault();
  shift(dragged, placeOf(row));
});
document.addEventListener('dragend', () => {
  mark(null);
  dragged?.classList.remove('is-dragged');
  dragged = null;
});
