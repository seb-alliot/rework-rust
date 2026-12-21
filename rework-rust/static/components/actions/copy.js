// <button data-copies="secret" data-copied="Copied">: copies the text of the
// element `secret`, then says so in place of its own text for a moment.
const SHOWN_FOR = 1600;

document.addEventListener('click', async ({ target }) => {
  const button = target.closest('button[data-copies]');
  if (!button || button.dataset.label) return;
  await navigator.clipboard.writeText(document.getElementById(button.dataset.copies).textContent);
  button.dataset.label = button.textContent;
  button.textContent = button.dataset.copied;
  setTimeout(() => {
    button.textContent = button.dataset.label;
    delete button.dataset.label;
  }, SHOWN_FOR);
});
