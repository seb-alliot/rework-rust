// The tab of the cell that is shown: what the page says above the tabs steps
// aside on the tab that says it itself, and a button may lead to a tab.
import { onPage } from 'kotbo/page';

const tabOf = (id) => document.getElementById(`tab-${id}`);

/** The tab shown now; the only one when the page has no tab to pick. */
export const shownTab = () =>
  document.querySelector('#wb [role="tab"][aria-selected="true"]')?.id.slice('tab-'.length) ?? document.getElementById('wb').dataset.shown;

function stepAside() {
  const shown = shownTab();
  for (const said of document.querySelectorAll('[data-not-on-tab]')) said.hidden = said.dataset.notOnTab === shown;
}

onPage('#wb', (_, signal) => {
  document.addEventListener('click', ({ target }) => {
    const leads = target.closest('[data-shows-tab]');
    if (leads) tabOf(leads.dataset.showsTab)?.click();
    // The tabs' own script has picked the tab by now or does it next.
    if (leads || target.closest('#wb [role="tab"]')) queueMicrotask(stepAside);
  }, { signal });
  document.addEventListener('keyup', ({ target }) => {
    if (target.closest?.('#wb [role="tab"]')) stepAside();
  }, { signal });
  // What is above the tabs was drawn again.
  document.addEventListener('kotbo:added', ({ target }) => {
    if (target.id === 'wb-above') stepAside();
  }, { signal });
  // The page came back on a tab it was asked for: its address forgets it.
  if (new URLSearchParams(location.search).has('tab')) history.replaceState(history.state, '', location.pathname);
});
