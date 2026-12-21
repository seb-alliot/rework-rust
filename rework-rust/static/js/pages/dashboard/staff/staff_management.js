// The dialogs of `pages/dashboard/staff/staff_management.html`: what one more
// warning leads to, what is still missing, and the page behind the settings.
const warning = document.querySelector('#warn-member form');
if (warning) {
  const next = JSON.parse(warning.dataset.next);
  const picked = warning.querySelector('[name="staffUserId"]');
  const search = warning.querySelector('.search-select input');
  const follow = () => {
    for (const stage of warning.querySelectorAll('[data-stage]')) stage.hidden = Number(stage.dataset.stage) !== next[picked.value];
    search.setCustomValidity(picked.value ? '' : warning.dataset.pickFirst);
  };
  picked.addEventListener('change', follow);
  follow();
}

// A reason of spaces is none.
for (const field of document.querySelectorAll('[data-says-why]')) {
  const check = () => field.setCustomValidity(field.value.trim() ? '' : field.dataset.saysWhy);
  field.addEventListener('input', check);
  check();
}

const poll = document.querySelector('[data-needs-two]');
if (poll) {
  const check = () => {
    const [first, ...others] = poll.querySelectorAll('[name="options"]');
    const filled = [first, ...others].filter(({ value }) => value.trim()).length;
    first.setCustomValidity(filled < 2 ? poll.dataset.needsTwo : '');
  };
  poll.addEventListener('input', check);
  check();
}

// The figures behind follow the thresholds.
const settings = document.querySelector('#staff-settings');
if (settings) {
  let isChanged = false;
  settings.addEventListener('kotbo:written', () => { isChanged = true; });
  settings.addEventListener('close', () => { if (isChanged) location.reload(); });
}
