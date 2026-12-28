// A list of the console, searched and narrowed without asking the server, under
// `components/admin/list_tools.html`:
//   <div data-searched-list>
//   <tr data-words="…" data-states="…">  in its `tbody`: what it is searched by, and
//                                        the states it is picked by
//   <tbody data-unread>                  the list couldn't be read: nothing is shown
//   <th aria-sort="…"><button data-sorts="total">  sorts it by the `data-sort-total` of
//                                        its rows (`components/admin/sorted_heading.html`)
//   <tr data-idle>, <button data-shows-idle data-other="…">  left out until the button is
//                                        pressed or they are searched
//   <div data-first="15">, <button data-shows-every data-all="…{n}" data-fewer="…" hidden>
//                                        only the first rows until the button is pressed
//   <… data-none-yet>, <… data-none-found>  without any row, and when none is kept
import { onPage } from 'kotbo/page';

onPage('[data-searched-list]', (list, signal) => {
  const field = list.querySelector('input[type="search"]');
  const clear = list.querySelector('[data-clears]');
  const count = list.querySelector('.admin-tools__count');
  const idle = list.querySelector('[data-shows-idle]');
  const every = list.querySelector('[data-shows-every]');
  const first = every ? Number(list.dataset.first) : Infinity;
  const { lang } = document.documentElement;
  const plural = new Intl.PluralRules(lang);
  const written = new Intl.NumberFormat(lang === 'fr' ? 'fr-FR' : 'en-GB');
  const names = new Intl.Collator(lang, { sensitivity: 'base' });

  let sorted = sortedBy(list.querySelector('th[aria-sort]'));
  let state = list.querySelector('[data-picks]').dataset.picks;

  const isIn = (row, wanted) => !wanted || row.dataset.states.split(' ').includes(wanted);

  const isLeftOut = (row) => 'idle' in row.dataset && idle?.getAttribute('aria-pressed') !== 'true';

  /** What the heading of a column sorts by; `null` for a table left as it comes. */
  function sortedBy(heading) {
    return heading && { by: `data-sort-${heading.querySelector('[data-sorts]').dataset.sorts}`, isDown: heading.getAttribute('aria-sort') === 'descending' };
  }

  function compare(one, other) {
    const [first, second] = [one, other].map((row) => row.getAttribute(sorted.by));
    const order = first === '' || second === '' || Number.isNaN(first - second) ? names.compare(first, second) : first - second;
    return sorted.isDown ? -order : order;
  }

  function draw() {
    const body = list.querySelector('tbody');
    const rows = [...body.rows];
    if (sorted) body.append(...rows.sort(compare));
    const asked = field.value.trim().toLowerCase();
    let kept = 0;
    for (const row of rows) {
      row.hidden = (!asked && isLeftOut(row)) || !isIn(row, state) || !row.dataset.words.toLowerCase().includes(asked);
      kept += !row.hidden;
      if (kept > first && every.getAttribute('aria-expanded') !== 'true') row.hidden = true;
    }
    list.hidden = 'unread' in body.dataset;
    clear.hidden = !field.value;
    count.textContent = (plural.select(kept) === 'one' ? count.dataset.one : count.dataset.many).replace('{n}', written.format(kept));
    list.querySelector('[data-none-yet]').hidden = rows.length > 0;
    list.querySelector('[data-none-found]').hidden = !rows.length || kept > 0;
    if (every) {
      every.hidden = kept <= first;
      every.textContent = every.getAttribute('aria-expanded') === 'true' ? every.dataset.fewer : every.dataset.all.replace('{n}', written.format(kept));
    }
    for (const button of list.querySelectorAll('[data-picks]')) {
      button.querySelector('.filters__count').textContent = written.format(rows.filter((row) => !isLeftOut(row) && isIn(row, button.dataset.picks)).length);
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
  idle?.addEventListener('click', () => {
    idle.setAttribute('aria-pressed', idle.getAttribute('aria-pressed') !== 'true');
    [idle.textContent, idle.dataset.other] = [idle.dataset.other, idle.textContent];
    draw();
  });
  every?.addEventListener('click', () => {
    every.setAttribute('aria-expanded', every.getAttribute('aria-expanded') !== 'true');
    draw();
  });
  list.addEventListener('click', ({ target }) => {
    const pick = target.closest('[data-picks]');
    const heading = target.closest('[data-sorts]')?.closest('th');
    if (pick) state = pick.dataset.picks;
    else if (heading) {
      const order = heading.getAttribute('aria-sort') === 'ascending' ? 'descending' : 'ascending';
      for (const other of list.querySelectorAll('th[aria-sort]')) other.removeAttribute('aria-sort');
      heading.setAttribute('aria-sort', order);
      sorted = sortedBy(heading);
    } else return;
    draw();
  });
  document.addEventListener('keydown', (event) => {
    if (event.key !== '/' || event.ctrlKey || event.metaKey || event.altKey || document.querySelector('dialog[open]')) return;
    if (event.target.matches('input, textarea, [contenteditable]')) return;
    event.preventDefault();
    field.focus();
  }, { signal });
  document.addEventListener('kotbo:replaced', ({ target }) => {
    if (list.contains(target)) draw();
  }, { signal });

  draw();
});
