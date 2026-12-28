// The window that moves members between the clans: `components/clans/rebalance.html`.
// The server draws the plan; any setting changed afterwards takes it away, so that
// nothing but what is shown is ever launched.
const ID = 'clan-rebalance-form';
const LAUNCH = '/rebalance/launch';
const askedBy = ({ requestConfig }) => (requestConfig?.elt?.id !== ID ? '' : requestConfig.path.includes(LAUNCH) ? 'launch' : 'plan');
const formOf = () => document.getElementById(ID);
const planOf = () => document.getElementById('clan-rebalance-plan');

// What is being asked for: the plan, or its launch.
let asked = '';
document.addEventListener('kotbo:leaves', () => { asked = ''; });

/** What a button says while it works, and otherwise. */
function say(place, isBusy) {
  place.dataset.usual ??= place.textContent;
  place.textContent = isBusy ? place.dataset.busy : place.dataset.usual;
}

function showState() {
  const form = formOf();
  if (!form) return;
  const plan = planOf();
  const mode = form.elements.mode.value;
  const isLoading = asked === 'plan';
  const hasPlan = Boolean(plan.querySelector('.clan-plan'));
  const hasTargets = Boolean(form.querySelector('[name="target"]:checked'));
  const label = form.querySelector('[data-previews]');
  const previews = label.closest('button');
  previews.disabled = isLoading || !hasTargets;
  previews.title = hasTargets ? '' : previews.dataset.refused;
  say(label, isLoading);
  const redraws = form.querySelector('[data-redraws]');
  redraws.hidden = mode !== 'random' || !hasPlan;
  redraws.disabled = isLoading;
  form.querySelector('[data-most-active]').hidden = mode !== 'most_active';
  for (const button of plan.querySelectorAll('button')) button.disabled = isLoading;
  const { size } = form.elements;
  size.dataset.usual ??= size.placeholder;
  size.placeholder = plan.dataset.size ?? size.dataset.usual;
  // Only there when the plan has moves.
  const word = plan.querySelector('[data-word]');
  const isConfirmed = word?.value.trim().toUpperCase() === word?.dataset.word.toUpperCase();
  const launches = form.closest('dialog').querySelector('[data-launches]');
  launches.disabled = !(word && isConfirmed && !asked);
  say(launches, asked === 'launch');
}

/** The plan no longer matches the settings; an answer still to come neither. */
function forget({ keepsExcluded = false } = {}) {
  const form = formOf();
  window.htmx?.trigger(form, 'htmx:abort');
  const plan = planOf();
  for (const part of [...plan.children]) if (!keepsExcluded || part.dataset.kept === undefined) part.remove();
  plan.hidden = true;
  delete plan.dataset.size;
  showState();
}

document.addEventListener('change', ({ target }) => {
  if (target.form && target.form === formOf() && ['mode', 'target'].includes(target.name)) forget();
});
document.addEventListener('input', ({ target }) => {
  if (!target.form || target.form !== formOf()) return;
  if (['size', 'protect'].includes(target.name)) forget({ keepsExcluded: true });
  else if (target.name === 'confirm') showState();
});
// Another draw, with everyone in it.
document.addEventListener('click', ({ target }) => {
  if (!formOf() || !target.closest('[data-redraws]')) return;
  forget();
  formOf().requestSubmit();
});

document.addEventListener('htmx:beforeRequest', ({ detail }) => {
  const now = askedBy(detail);
  if (!now) return;
  asked = now;
  showState();
});
document.addEventListener('htmx:afterRequest', ({ detail }) => {
  if (!askedBy(detail)) return;
  asked = '';
  showState();
});
// Opened again, it starts from the clans as they are. This event doesn't bubble.
document.addEventListener('close', ({ target }) => {
  if (target.id !== 'clan-rebalance' || asked === 'launch') return;
  formOf().reset();
  forget();
}, true);
document.addEventListener('kotbo:added', showState);
showState();
