// The tiers of `role_tiers.html`, by the rules of the bot: a threshold and a role
// each, both of them used once. Unchanged, they aren't sent.
const box = document.querySelector('[data-role-tiers]');
const form = box.closest('form');
const refused = box.querySelector('[data-tiers-refused]');
const refusals = JSON.parse(box.dataset.refusals);

const tiers = () => [...box.querySelectorAll('[data-row]')].map((row) => ({ row, threshold: row.querySelector('[name="threshold"]'), role: row.querySelector('[name="roleId"]') }));
const sent = () => JSON.stringify(tiers().map(({ threshold, role }) => [Number(threshold.value), role.value]));

function check() {
  const [thresholds, roles] = [new Set(), new Set()];
  let first = '';
  const refuse = (field, reason) => {
    field.setCustomValidity(reason);
    first ||= reason;
  };
  for (const { row, threshold, role } of tiers()) {
    threshold.setCustomValidity('');
    role.setCustomValidity('');
    if (!threshold.validity.valid) refuse(threshold, refusals.threshold);
    else if (!role.value) refuse(role, refusals.role);
    else if (thresholds.has(Number(threshold.value))) refuse(threshold, refusals.sameThreshold);
    else if (roles.has(role.value)) refuse(role, refusals.sameRole);
    thresholds.add(Number(threshold.value));
    roles.add(role.value);
    const removes = row.querySelector('[data-removes]');
    removes?.setAttribute('aria-label', removes.dataset.label.replace('{threshold}', threshold.value));
  }
  refused.textContent = first;
  refused.hidden = !first;
}

const saved = sent();
form.addEventListener('kotbo:write', ({ detail }) => {
  if (sent() === saved) for (const body of detail.bodies) delete body.tiers;
});
// The new one comes after the highest.
box.addEventListener('kotbo:added', ({ target }) => {
  const own = target.querySelector('[name="threshold"]');
  const highest = Math.max(0, ...tiers().filter(({ threshold }) => threshold !== own).map(({ threshold }) => Number(threshold.value)));
  own.value = Math.min(highest + Number(box.dataset.step), Number(box.dataset.highest));
});
for (const type of ['input', 'change']) box.addEventListener(type, check);
check();
