// Puts the questions of a form in order, dragged by their grip.

/** `onMoved` receives the question dropped, and the one whose place it takes. */
export function putInOrder(list, onMoved) {
  let dragged = null;
  const targetOf = ({ target }) => dragged && target.closest?.('[data-question]');
  const mark = (card) => {
    for (const one of list.children) one.classList.toggle('is-target', one === card && card !== dragged);
  };
  list.addEventListener('dragstart', (event) => {
    if (!event.target.matches?.('.form-question__grip')) return;
    dragged = event.target.closest('[data-question]');
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('text/plain', '');
    event.dataTransfer.setDragImage(dragged, 0, 0);
  });
  list.addEventListener('dragover', (event) => {
    const card = targetOf(event);
    if (!card) return;
    event.preventDefault();
    mark(card);
  });
  list.addEventListener('drop', (event) => {
    const card = targetOf(event);
    if (!card) return;
    event.preventDefault();
    if (card === dragged) return;
    onMoved(dragged.dataset.question, card.dataset.question);
  });
  list.addEventListener('dragend', () => {
    dragged = null;
    mark(null);
  });
}
