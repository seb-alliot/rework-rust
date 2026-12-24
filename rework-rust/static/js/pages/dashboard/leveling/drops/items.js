// The items of the game that may fall: picked among the catalogue, each with its
// share of the draw. The server gives the line of a new one. The shares must make a
// hundred to be saved.
import { notices } from 'kotbo/notices';
import { ITEMS, fill, follow, form, partOf, settingsOf, whenDrawn } from './form_state.js';

const TINTS = 4;
let pool;
let part;
let fold;
let rows;
let chips;
let most;
let leastWeight;
let sharesTotal;

const shares = () => settingsOf(ITEMS).items;
const totalOf = (items) => items.reduce((total, item) => total + (item.weight ?? 0), 0);
const rowOf = (id) => [...rows.children].find((row) => row.querySelector('[data-field="itemId"]').value === id);

/** A hundred shared out evenly, what is left going to the first ones. */
function balance() {
  const fields = [...rows.querySelectorAll('[data-field="weight"]')];
  const share = Math.floor(sharesTotal / fields.length);
  let left = sharesTotal - share * fields.length;
  for (const field of fields) {
    const more = left > 0 ? 1 : 0;
    left -= more;
    field.value = Math.max(leastWeight, share + more);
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
  const isFull = items.length >= most;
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
    piece.style.width = `${Math.max(0, item.weight ?? 0) / Math.max(total, sharesTotal) * 100}%`;
    return piece;
  }));
  [...rows.children].forEach((row, index) => { row.querySelector('.drops-share__tint').dataset.tint = index % TINTS; });

  const isBalanced = !items.length || total === sharesTotal;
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

/** The form has edits to save, or no longer has. */
const edited = () => part.dispatchEvent(new Event('change', { bubbles: true }));

function pick({ target }) {
  const chip = target.closest('[data-picks]');
  if (chip) {
    const row = rowOf(chip.dataset.picks);
    if (!row) {
      // `hx-get` of the chip: its line comes with what is left to reach a hundred.
      if (shares().length < most) window.htmx?.trigger(chip, 'picked');
      return;
    }
    row.remove();
  } else if (target.closest('[data-balances]')) balance();
  else return;
  edited();
}

// Before the form is sent: a share only reads as a percentage out of a hundred.
function check(event) {
  const items = shares();
  const total = totalOf(items);
  if (event.target !== form || !items.length || total === sharesTotal) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  notices.error(fill(pool.dataset.totalError, { total }));
}

document.addEventListener('kotbo:added', ({ target }) => {
  if (rows?.contains(target) && target.matches('[data-share-of]')) edited();
});

whenDrawn(() => {
  pool = document.getElementById('drop-items-body');
  part = partOf(ITEMS);
  fold = pool.closest('details');
  rows = document.getElementById('drop-shares-rows');
  chips = [...pool.querySelectorAll('[data-picks]')];
  most = Number(pool.dataset.most);
  leastWeight = Number(pool.dataset.leastWeight);
  sharesTotal = Number(pool.dataset.weightsTotal);
  pool.addEventListener('click', pick);
  pool.querySelector('[data-item-search]')?.addEventListener('input', (event) => {
    // Not a setting: the form has nothing to hear of it.
    event.stopPropagation();
    search(event.target.value);
  });
  form.addEventListener('submit', check, true);
  follow(draw);
});
