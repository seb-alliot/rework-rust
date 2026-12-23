// The items of the game that may fall: picked among the catalogue, each with its
// share of the draw. The shares must make a hundred to be saved.
import { notices } from 'kotbo/notices';
import { ITEMS, fill, follow, form, partOf, settingsOf } from './form_state.js';

const TINTS = 4;
const pool = document.getElementById('drop-items-body');
const part = partOf(ITEMS);
const fold = pool.closest('details');
const rows = pool.querySelector('.drops-shares__rows');
const { most, leastWeight, mostWeight, totalError } = pool.dataset;
const TOTAL = Number(pool.dataset.weightsTotal);
const chips = [...pool.querySelectorAll('[data-picks]')];

const shares = () => settingsOf(ITEMS).items;
const totalOf = (items) => items.reduce((total, item) => total + (item.weight ?? 0), 0);
const rowOf = (id) => [...rows.children].find((row) => row.querySelector('[name="itemId"]').value === id);

function add(chip) {
  const row = pool.querySelector('template[data-share]').content.firstElementChild.cloneNode(true);
  const weight = row.querySelector('[name="weight"]');
  // What is left to reach a hundred: one figure to correct, not one to find.
  const left = TOTAL - totalOf(shares());
  row.querySelector('[name="itemId"]').value = chip.dataset.picks;
  row.querySelector('.drops-share__name').textContent = `${chip.dataset.emoji} ${chip.dataset.name}`;
  weight.value = Math.min(Number(mostWeight), Math.max(Number(leastWeight), left));
  weight.setAttribute('aria-label', fill(weight.dataset.label, { item: chip.dataset.name }));
  rows.append(row);
}

/** A hundred shared out evenly, what is left going to the first ones. */
function balance() {
  const fields = [...rows.querySelectorAll('[name="weight"]')];
  const share = Math.floor(TOTAL / fields.length);
  let left = TOTAL - share * fields.length;
  for (const field of fields) {
    const more = left > 0 ? 1 : 0;
    left -= more;
    field.value = Math.max(Number(leastWeight), share + more);
  }
}

const folded = (text) => text.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase().trim();

function search(asked) {
  const wanted = folded(asked);
  for (const chip of chips) chip.hidden = !folded(chip.dataset.name).includes(wanted);
  for (const group of pool.querySelectorAll('.drops-rarity')) group.hidden = !group.querySelector('[data-picks]:not([hidden])');
  pool.querySelector('[data-no-item]').hidden = !wanted || chips.some((chip) => !chip.hidden);
}

function draw() {
  const items = shares();
  const total = totalOf(items);
  const isFull = items.length >= Number(most);
  for (const chip of chips) {
    const isPicked = items.some((item) => item.itemId === chip.dataset.picks);
    chip.setAttribute('aria-pressed', isPicked);
    chip.disabled = !isPicked && isFull;
  }
  pool.querySelector('.drops-shares').hidden = !items.length;
  // Shares over a hundred are brought back to the width of the bar.
  const bar = pool.querySelector('.drops-shares__bar');
  bar.replaceChildren(...items.map((item, index) => {
    const piece = document.createElement('span');
    piece.dataset.tint = index % TINTS;
    piece.style.width = `${Math.max(0, item.weight ?? 0) / Math.max(total, TOTAL) * 100}%`;
    return piece;
  }));
  [...rows.children].forEach((row, index) => { row.querySelector('.drops-share__tint').dataset.tint = index % TINTS; });

  const isBalanced = !items.length || total === TOTAL;
  for (const said of fold.querySelectorAll('[data-total]')) {
    said.textContent = fill(said.dataset.text, { total });
    said.classList.toggle('drops-warning', !isBalanced);
    // In the title, it is only said of shares that can't be saved.
    if (said.closest('summary')) said.hidden = isBalanced;
  }
  const summary = fold.querySelector('[data-pool-summary]');
  summary.textContent = fill(summary.dataset.text, { count: items.length, total });
  const said = pool.querySelector('[data-pool-said]');
  said.textContent = items.length ? said.dataset.full : said.dataset.empty;
}

pool.addEventListener('click', ({ target }) => {
  const chip = target.closest('[data-picks]');
  if (chip) {
    const row = rowOf(chip.dataset.picks);
    if (row) row.remove();
    else if (shares().length < Number(most)) add(chip);
  } else if (target.closest('[data-balances]')) balance();
  else return;
  // The form has edits to save, or no longer has.
  part.dispatchEvent(new Event('change', { bubbles: true }));
});
pool.querySelector('[data-item-search]')?.addEventListener('input', (event) => {
  // Not a setting: the form has nothing to hear of it.
  event.stopPropagation();
  search(event.target.value);
});

// Before the form is sent: a share only reads as a percentage out of a hundred.
form.addEventListener('submit', (event) => {
  const items = shares();
  const total = totalOf(items);
  if (!items.length || total === TOTAL) return;
  event.preventDefault();
  event.stopPropagation();
  notices.error(fill(totalError, { total }));
}, true);

follow(draw);
