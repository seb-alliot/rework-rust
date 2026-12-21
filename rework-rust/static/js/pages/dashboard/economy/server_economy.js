// The page of the economy: what working earns at some level, and whether the black
// market sells a new item.
const example = document.querySelector('[data-work-example]');
if (example) {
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
const market = document.querySelector('[data-follows-rewards] input');
if (market) {
  const { form } = market;
  const rewards = ['levelXpReward', 'clanPointsReward', 'raidAssaultBonus'].map((name) => form.elements[name]).filter(Boolean);
  const follow = () => { market.checked = !rewards.some((field) => !field.matches(':disabled') && Number(field.value) > 0); };
  // The kind picked shows, or hides, the rewards before this one hears it.
  form.addEventListener('input', ({ target }) => rewards.includes(target) && follow());
  market.addEventListener('change', () => rewards.splice(0), { once: true });
}
