// <button data-copies="secret" data-copied="Copied">: copies the text of the
// element `secret`, then says so in place of its own text for a moment.
const SHOWN_FOR = 1600;
const busy = new WeakSet();

document.addEventListener('click', async ({ target }) => {
  const button = target.closest('button[data-copies]');
  if (!button || busy.has(button)) return;
  await navigator.clipboard.writeText(document.getElementById(button.dataset.copies).textContent);
  // Its icon too comes back.
  const own = [...button.childNodes];
  busy.add(button);
  button.textContent = button.dataset.copied;
  setTimeout(() => {
    button.replaceChildren(...own);
    busy.delete(button);
  }, SHOWN_FOR);
});
