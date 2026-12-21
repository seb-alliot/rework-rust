// The channels with a threshold of their own, one row each.
const box = document.querySelector('[data-channel-thresholds]');
const rows = box.querySelector('ul');
const picked = box.querySelector('select');
const adds = box.querySelector('[data-adds-threshold]');
// The tiers have fields of that name too.
const threshold = document.getElementById('threshold');

function check() {
  const taken = new Set([...rows.children].map((row) => row.dataset.channel));
  for (const option of picked.options) option.hidden = option.disabled = taken.has(option.value);
  adds.disabled = !picked.value;
  picked.parentElement.hidden = taken.size >= Number(box.dataset.most);
}

function changed() {
  picked.value = '';
  check();
  rows.dispatchEvent(new Event('input', { bubbles: true }));
}

picked.addEventListener('change', check);
adds.addEventListener('click', () => {
  const name = picked.selectedOptions[0].textContent;
  const row = box.querySelector('template').content.cloneNode(true).firstElementChild;
  const field = row.querySelector('input');
  row.dataset.channel = picked.value;
  row.querySelector('span').textContent = name;
  field.name = `channelThresholds.${picked.value}`;
  field.value = threshold.value;
  for (const one of row.querySelectorAll('[data-label]')) one.setAttribute('aria-label', one.dataset.label.replace('{name}', () => name));
  rows.append(row);
  changed();
  field.focus();
});
rows.addEventListener('click', ({ target }) => {
  if (!target.closest('[data-removes-threshold]')) return;
  target.closest('li').remove();
  picked.focus();
  changed();
});
check();
