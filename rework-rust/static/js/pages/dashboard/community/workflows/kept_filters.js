// The filters of the list and of its journal, which `Workflows.svelte` keeps while the
// editor, a replay or the starting points are open. Each of these is a page here: the
// filters are handed over to the next one, and only to that one.
import { onPage } from 'kotbo/page';
import { openPage } from 'kotbo/show';

const KEY = 'kotbo:workflow-filters';
const OF_JOURNAL = ['run_status', 'run_workflow'];
/** The address of the list. */
let here;

function received() {
  try {
    const { from, ...filters } = JSON.parse(sessionStorage.getItem(KEY) ?? '{}');
    sessionStorage.removeItem(KEY);
    return from === here ? filters : {};
  } catch {
    // The browser keeps nothing: the list opens without a filter.
    return {};
  }
}

/** `journal`: what its filters add to the address. */
export const kept = {};

// The address holds those of the journal, unless it is the one of the editor.
function readJournal() {
  const asked = new URLSearchParams(location.search);
  if (['edit', 'template', 'view', 'execution'].some((name) => asked.has(name))) return;
  const filters = OF_JOURNAL.filter((name) => asked.get(name)).map((name) => [name, asked.get(name)]);
  kept.journal = new URLSearchParams(filters).toString();
}
onPage('[data-workflow-app]', (app, signal) => {
  here = app.dataset.here;
  Object.assign(kept, { state: 'all', words: '', journal: '' }, received());
  readJournal();
  document.addEventListener('htmx:afterSettle', readJournal, { signal });
});

/** Hands the filters over to the page about to open. */
function handOver() {
  try {
    sessionStorage.setItem(KEY, JSON.stringify({ from: here, ...kept }));
  } catch {
    // The list then opens without a filter.
  }
}

const listAddress = () => (kept.journal ? `${here}?${kept.journal}` : here);

/** Opens another address of the page; without any, the list as it was left. */
export function goTo(address = listAddress()) {
  handOver();
  openPage(address);
}

document.addEventListener('click', (event) => {
  const link = event.target.closest('[data-workflow-page] a[href]');
  if (!link || link.pathname !== here || link.hasAttribute('hx-get') || event.ctrlKey || event.metaKey || event.shiftKey) return;
  if (!link.search) link.href = listAddress();
  handOver();
}, { capture: true });
