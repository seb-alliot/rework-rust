// The tiers of `role_tiers.html`, by the rules of the bot: a threshold and a role
// each, both of them used once.
const tiersOf = (box) => [...box.querySelectorAll('[data-row]')].map((row) => ({ row, threshold: row.querySelector('[name$="_threshold"]'), role: row.querySelector('[name$="_role"]') }));

function check(box) {
  const refused = box.querySelector('[data-tiers-refused]');
  const refusals = JSON.parse(box.dataset.refusals);
  const [thresholds, roles] = [new Set(), new Set()];
  let first = '';
  const refuse = (field, reason) => {
    field.setCustomValidity(reason);
    first ||= reason;
  };
  for (const { row, threshold, role } of tiersOf(box)) {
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

const checkAll = (within) => within.querySelectorAll('[data-role-tiers]').forEach(check);
for (const type of ['input', 'change']) {
  document.addEventListener(type, ({ target }) => {
    const box = target.closest('[data-role-tiers]');
    if (box) check(box);
  });
}
// A line the server sent is an edit of the form, and needs a role.
document.addEventListener('kotbo:added', ({ target }) => {
  const box = target.closest('[data-role-tiers]');
  if (box) target.dispatchEvent(new Event('input', { bubbles: true }));
  else checkAll(target);
});
checkAll(document);
