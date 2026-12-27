// A list of choices repeated in many fields is written once in the page:
//   <template data-options="channels">        its `<option>`s
//   <select data-options-from="channels">     gets those it doesn't hold yet
// Before `search_select.js` and `multi_select.js`, which read them.
function fill(select) {
  const own = new Map([...select.options].map((option) => [option.value, option]));
  const picked = [...select.selectedOptions];
  const shared = [...document.querySelectorAll('template[data-options]')].find((each) => each.dataset.options === select.dataset.optionsFrom);
  if (!shared) return;
  // Those it holds take their place among the others.
  select.append(...[...shared.content.children].map((option) => own.get(option.value) ?? option.cloneNode(true)));
  for (const option of picked) option.selected = true;
}

const fillAll = (within) => within.querySelectorAll('[data-options-from]').forEach(fill);
fillAll(document);
// A row added by `repeated_rows.js`, or a page. Before the scripts that read the fields.
document.addEventListener('kotbo:added', ({ target }) => fillAll(target), { capture: true });
