// The events of a webhook, by group: `_webhook_window.html`.
//   <button data-picks-group data-all="…" data-none="…">  checks every box of its group,
//                                  or none once they all are, and says which
const boxesOf = (button) => [...button.closest('.hook-group').querySelectorAll('input[name="events"]')];
const areAllPicked = (button) => boxesOf(button).every(({ checked }) => checked);

function name(button) {
  button.textContent = areAllPicked(button) ? button.dataset.none : button.dataset.all;
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-picks-group]');
  if (!button) return;
  const isPicked = !areAllPicked(button);
  for (const box of boxesOf(button)) box.checked = isPicked;
  name(button);
});

document.addEventListener('change', ({ target }) => {
  const button = target.closest('.hook-group')?.querySelector('[data-picks-group]');
  if (button) name(button);
});
