// Shows the panel of the picked tab. The arrows, Home and End move along.
const MOVES = {
  ArrowRight: (at, count) => (at + 1) % count,
  ArrowLeft: (at, count) => (at - 1 + count) % count,
  Home: () => 0,
  End: (_, count) => count - 1,
};

function select(tabs, picked) {
  for (const tab of tabs) {
    const isPicked = tab === picked;
    tab.setAttribute('aria-selected', String(isPicked));
    tab.tabIndex = isPicked ? 0 : -1;
    const panel = document.getElementById(tab.getAttribute('aria-controls'));
    if (panel) panel.hidden = !isPicked;
  }
  picked.focus();
}

const tabsAround = (target) => {
  const tab = target.closest('.tabs [role="tab"]');
  return tab && { tab, tabs: [...tab.closest('[role="tablist"]').querySelectorAll('[role="tab"]')] };
};

document.addEventListener('click', (event) => {
  const found = tabsAround(event.target);
  if (found) select(found.tabs, found.tab);
});

document.addEventListener('keydown', (event) => {
  const move = MOVES[event.key];
  const found = move && tabsAround(event.target);
  if (!found) return;
  event.preventDefault();
  select(found.tabs, found.tabs[move(found.tabs.indexOf(found.tab), found.tabs.length)]);
});
