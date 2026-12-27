// Shows the shortcuts of the member in the bar of a phone (`phone_tab_bar.html`), in
// their order: run where it is written, before anything is painted. `kotbo.js` takes
// over, with the same rules, once they change them.
(() => {
  const bar = document.currentScript.previousElementSibling;
  const { slots, storage, defaults } = bar.dataset;
  const tabs = new Map([...bar.querySelectorAll('[data-kotbo-nav]')].map((tab) => [tab.dataset.kotboNav, tab]));
  // The order of the menu, which `kotbo.js` falls back on.
  bar.kotboMenu = [...tabs.keys()];

  let chosen = [];
  try {
    chosen = JSON.parse(localStorage.getItem(storage)) ?? [];
  } catch {
    // Nothing readable was kept.
  }
  const open = (paths) => (Array.isArray(paths) ? [...new Set(paths)].filter((path) => tabs.has(path)) : []);
  let shown = open(chosen);
  if (!shown.length) shown = [...new Set([...open(JSON.parse(defaults)), ...tabs.keys()])];
  shown = shown.slice(0, Number(slots));

  const more = bar.querySelector('[data-kotbo-more]');
  for (const [path, tab] of tabs) {
    tab.removeAttribute('data-kotbo-style');
    if (!shown.includes(path)) tab.style.display = 'none';
  }
  for (const path of shown) bar.insertBefore(tabs.get(path), more);
})();
