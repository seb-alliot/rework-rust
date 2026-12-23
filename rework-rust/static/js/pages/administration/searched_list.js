// A list of the console, searched and narrowed without asking the server, under
// `components/admin/list_tools.html`:
//   <div data-searched-list>
//   <tr data-words="…" data-states="…">  in its `tbody`: what it is searched by, and
//                                        the states it is picked by
//   <tbody data-unread>                  the list couldn't be read: nothing is shown
//   <… data-none-yet>, <… data-none-found>  without any row, and when none is kept
const list = document.querySelector('[data-searched-list]');
const field = list.querySelector('input[type="search"]');
const clear = list.querySelector('[data-clears]');
const count = list.querySelector('.admin-tools__count');
const { lang } = document.documentElement;
const plural = new Intl.PluralRules(lang);
const written = new Intl.NumberFormat(lang === 'fr' ? 'fr-FR' : 'en-GB');

let state = list.querySelector('[data-picks]').dataset.picks;

const isIn = (row, wanted) => !wanted || row.dataset.states.split(' ').includes(wanted);

function draw() {
  const body = list.querySelector('tbody');
  const rows = [...body.rows];
  const asked = field.value.trim().toLowerCase();
  let kept = 0;
  for (const row of rows) {
    row.hidden = !isIn(row, state) || !row.dataset.words.toLowerCase().includes(asked);
    kept += !row.hidden;
  }
  list.hidden = 'unread' in body.dataset;
  clear.hidden = !field.value;
  count.textContent = (plural.select(kept) === 'one' ? count.dataset.one : count.dataset.many).replace('{n}', written.format(kept));
  list.querySelector('[data-none-yet]').hidden = rows.length > 0;
  list.querySelector('[data-none-found]').hidden = !rows.length || kept > 0;
  for (const button of list.querySelectorAll('[data-picks]')) {
    button.querySelector('.filters__count').textContent = written.format(rows.filter((row) => isIn(row, button.dataset.picks)).length);
    if (button.dataset.picks === state) button.setAttribute('aria-current', 'true');
    else button.removeAttribute('aria-current');
  }
}

field.addEventListener('input', draw);
clear.addEventListener('click', () => {
  field.value = '';
  field.focus();
  draw();
});
list.addEventListener('click', ({ target }) => {
  const pick = target.closest('[data-picks]');
  if (!pick) return;
  state = pick.dataset.picks;
  draw();
});
document.addEventListener('keydown', (event) => {
  if (event.key !== '/' || event.ctrlKey || event.metaKey || event.altKey || document.querySelector('dialog[open]')) return;
  if (event.target.matches('input, textarea, [contenteditable]')) return;
  event.preventDefault();
  field.focus();
});
document.addEventListener('kotbo:replaced', ({ target }) => {
  if (list.contains(target)) draw();
});

draw();
