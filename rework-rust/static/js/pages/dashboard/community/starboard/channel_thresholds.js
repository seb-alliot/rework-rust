// The channels with a threshold of their own: one is picked once, and the server
// gives its row.
const boxOf = (target) => target.closest?.('[data-channel-thresholds]');

function check(box) {
  const picked = box.querySelector('select');
  if (!picked) return;
  const taken = new Set([...box.querySelectorAll('[data-row]')].map((row) => row.dataset.channel));
  for (const option of picked.options) option.hidden = option.disabled = taken.has(option.value);
  if (picked.selectedOptions[0]?.disabled) picked.value = '';
  box.querySelector('[data-adds]').disabled = !picked.value;
  picked.parentElement.hidden = taken.size >= Number(box.dataset.most);
}

document.addEventListener('change', ({ target }) => {
  const box = boxOf(target);
  if (box) check(box);
});
document.addEventListener('click', ({ target }) => {
  const removes = target.closest('[data-removes-threshold]');
  if (!removes) return;
  const box = boxOf(removes);
  removes.closest('[data-row]').remove();
  check(box);
  box.querySelector('select').focus();
  box.dispatchEvent(new Event('input', { bubbles: true }));
});
const checkAll = (within) => within.querySelectorAll('[data-channel-thresholds]').forEach(check);
document.addEventListener('kotbo:added', ({ target }) => {
  const box = boxOf(target);
  if (!box) return checkAll(target);
  check(box);
  target.querySelector('[type="number"]')?.focus();
  target.dispatchEvent(new Event('input', { bubbles: true }));
});
checkAll(document);
