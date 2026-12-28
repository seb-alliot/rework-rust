// The page of the economy: what working earns at some level, whether the black market
// sells a new item, the discount of a code and the settings of the shop. Its tabs change
// in place.
function followWork(example) {
  const { elements } = example.closest('form');
  const amount = (name) => Number(elements[name].value);
  const write = () => {
    const bonus = Number(example.dataset.level) * amount('workLevelBonus');
    const values = { min: amount('workRewardMin') + bonus, max: amount('workRewardMax') + bonus, xp: amount('workXpReward') };
    example.textContent = example.dataset.workExample.replace(/\{(min|max|xp)\}/g, (_, name) => values[name].toLocaleString(document.documentElement.lang));
  };
  elements.workRewardMin.form.addEventListener('input', write);
  write();
}

// An item that gives a reward of another module isn't sold there, unless the
// member says so.
function followRewards(market) {
  const { form } = market;
  const rewards = ['levelXpReward', 'clanPointsReward', 'raidAssaultBonus'].map((name) => form.elements[name]).filter(Boolean);
  const follow = () => { market.checked = !rewards.some((field) => !field.matches(':disabled') && Number(field.value) > 0); };
  // The kind picked shows, or hides, the rewards before this one hears it.
  form.addEventListener('input', ({ target }) => rewards.includes(target) && follow());
  market.addEventListener('change', () => rewards.splice(0), { once: true });
}

// A discount in percent goes up to 100.
function followDiscount(value) {
  const { mode } = value.form.elements;
  const follow = () => {
    if (mode.value === 'percent') value.max = value.dataset.mostPercent;
    else value.removeAttribute('max');
  };
  mode.addEventListener('change', follow);
  follow();
}

// The shop saves each of its settings as it is changed, and keeps the page as it is.
const changed = new Set();
const isShop = (form) => form?.id === 'shop-settings';
let isPutBack = false;
document.addEventListener('change', ({ target }) => {
  if (!isShop(target.form) || isPutBack) return;
  changed.add(target);
  // The server says what is wrong, for this field only.
  target.form.noValidate = true;
  target.form.requestSubmit();
});
let sent = [];
document.addEventListener('kotbo:leaves', () => {
  changed.clear();
  sent = [];
});
document.addEventListener('htmx:configRequest', ({ target, detail }) => {
  if (!isShop(target) || !changed.size) return;
  sent = [...changed];
  changed.clear();
  const { formData } = detail;
  const names = sent.map(({ name }) => name);
  for (const name of [...formData.keys()]) if (![...names, 'csrf_token', 'runique_form'].includes(name)) formData.delete(name);
  formData.set('shown', sent.filter(({ type }) => type === 'checkbox').map(({ name }) => name).join(','));
  for (const { type, name, value } of sent) if (type === 'number' && !value) formData.set(name, '0');
});
// A switch that was refused goes back.
for (const type of ['htmx:responseError', 'htmx:sendError']) {
  document.addEventListener(type, ({ target }) => {
    if (!isShop(target)) return;
    isPutBack = true;
    for (const field of sent.filter((one) => one.type === 'checkbox')) {
      field.checked = !field.checked;
      field.dispatchEvent(new Event('change', { bubbles: true }));
    }
    isPutBack = false;
  });
}

const dressed = new WeakSet();
function dress(within) {
  for (const [wanted, follow] of [['[data-work-example]', followWork], ['[data-follows-rewards] input[type="checkbox"]', followRewards], ['[data-most-percent]', followDiscount]]) {
    for (const one of within.querySelectorAll(wanted)) {
      if (dressed.has(one)) continue;
      dressed.add(one);
      follow(one);
    }
  }
}
dress(document);
document.addEventListener('kotbo:added', ({ target }) => dress(target));
