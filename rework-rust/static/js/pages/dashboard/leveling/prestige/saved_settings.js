// The settings of the prestige send only what changed: `form[data-saved]` holds
// what the bot has. A curve sent again would draw the ladder again, and replace
// one that was set tier by tier.
const same = (one, other) => JSON.stringify(one) === JSON.stringify(other);

// `kotbo:write` doesn't bubble: caught on its way down.
document.addEventListener('kotbo:write', ({ target, detail }) => {
  if (!target.matches?.('form[data-saved]')) return;
  const saved = JSON.parse(target.dataset.saved);
  detail.bodies = detail.bodies.map((body) =>
    Object.fromEntries(Object.entries(body).filter(([name, value]) => !(name in saved) || !same(value, saved[name]))));
}, true);
