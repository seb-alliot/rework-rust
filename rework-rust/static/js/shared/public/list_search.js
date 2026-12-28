// A list the visitor searches without asking the server, in `[data-list-search]`:
//   <input data-words-asked>          what is typed; whatever the accents, unless the
//                                     list has `data-accents-matter`
//   <select data-category-asked>      or one category only
//   <… data-words="…" data-category="…">   what is kept or hidden
//   <… data-group>                    hidden once nothing in it is kept
//   <… data-unless-searched>          hidden while something is typed
//   <… data-none>                     shown when nothing is kept
//   <button data-clears-search>
//   <… data-count-text="{n} articles" data-counts=".row" data-count-in="id">   how many of
//                                     them are kept there, or in the whole list
const lower = (text) => text.toLowerCase();
const plain = (text) => lower(text).normalize('NFD').replace(/\p{Diacritic}/gu, '');

for (const list of document.querySelectorAll('[data-list-search]')) {
  const field = list.querySelector('[data-words-asked]');
  const category = list.querySelector('[data-category-asked]');
  const read = 'accentsMatter' in list.dataset ? lower : plain;
  const look = () => {
    const asked = read(field.value);
    let kept = 0;
    for (const row of list.querySelectorAll('[data-words]')) {
      row.hidden = !read(row.dataset.words).includes(asked) || Boolean(category?.value && row.dataset.category !== category.value);
      if (!row.hidden) kept += 1;
    }
    for (const group of list.querySelectorAll('[data-group]')) group.hidden = !group.querySelector('[data-words]:not([hidden])');
    for (const aside of list.querySelectorAll('[data-unless-searched]')) aside.hidden = Boolean(asked);
    for (const none of list.querySelectorAll('[data-none]')) none.hidden = kept > 0;
    for (const clear of list.querySelectorAll('[data-clears-search]')) clear.hidden = !asked;
    for (const count of list.querySelectorAll('[data-count-text]')) {
      const { countText, counts, countIn } = count.dataset;
      const n = [...(countIn ? document.getElementById(countIn) : list).querySelectorAll(counts)].filter(({ hidden }) => !hidden).length;
      count.textContent = countText.replace('{n}', n);
      count.hidden = !n;
    }
  };
  look();
  field.addEventListener('input', look);
  category?.addEventListener('change', look);
  list.addEventListener('click', ({ target }) => {
    if (!target.closest('[data-clears-search]')) return;
    field.value = '';
    look();
    field.focus();
  });
}
