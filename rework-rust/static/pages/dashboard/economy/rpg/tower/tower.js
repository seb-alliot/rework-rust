// The tower besides its floors: the section opened last, and what `settings/` does of the
// settings. Its sections are drawn again in place: each is dressed as it comes.
import { showPart } from 'kotbo/show';
import { followDraft } from './settings/draft.js';
import { dressUpgrades } from './settings/upgrades.js';
import { dressMerchant, dressMore, dressReward, dressRules } from './settings/worked_out.js';

// The next visit starts where this one ended.
function keepPlace({ dataset: { towerPlace } }) {
  const kept = `kotbo_tower_nav_${location.pathname.split('/')[2]}`;
  try {
    const last = JSON.parse(localStorage.getItem(kept));
    if (location.search || !last?.view) {
      localStorage.setItem(kept, towerPlace);
      return;
    }
    const address = `${location.pathname}?${new URLSearchParams(last)}`;
    history.replaceState(history.state, '', address);
    showPart(address, '#rpg');
  } catch {
    // Nothing can be kept: it starts from the first section.
  }
}

const DRESSES = {
  '[data-tower-place]': keepPlace,
  'details[data-more]': dressMore,
  '#tower-rules': dressRules,
  '#tower-upgrades': dressUpgrades,
  '#tower-reward': dressReward,
  '#tower-merchant': dressMerchant,
};
const dressed = new WeakSet();
function dress() {
  for (const [wanted, dressOne] of Object.entries(DRESSES)) {
    for (const element of document.querySelectorAll(wanted)) {
      if (dressed.has(element)) continue;
      dressed.add(element);
      dressOne(element);
    }
  }
  followDraft();
}
dress();
document.addEventListener('kotbo:added', dress);
