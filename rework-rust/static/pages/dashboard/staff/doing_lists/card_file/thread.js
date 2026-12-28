// The thread of a card: everything (`all`), or its `comments` alone.
export function showThread(dialog, wanted) {
  const lines = [...document.querySelectorAll('#dl-thread .dl-thread > li')];
  const onlyComments = wanted === 'comments';
  let shown = 0;
  for (const line of lines) {
    line.hidden = onlyComments && !('comment' in line.dataset);
    if (!line.hidden) shown += 1;
  }
  const empty = document.getElementById('dl-thread-empty');
  if (empty) {
    empty.hidden = shown > 0;
    empty.textContent = empty.dataset[wanted];
  }
  for (const pill of dialog.querySelectorAll('[data-thread]')) pill.setAttribute('aria-pressed', String(pill.dataset.thread === wanted));
}
