// The dialogs of `pages/dashboard/staff/_staff_management_content.html`: what one more
// warning leads to, what is still missing, and the page behind the settings. Also in the
// file of a member, for its tab of the staff.
const PARTS = '#staff, #member-case';

function dress(part) {
  const warning = part.querySelector('#warn-member form');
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
  for (const field of part.querySelectorAll('[data-says-why]')) {
    const check = () => field.setCustomValidity(field.value.trim() ? '' : field.dataset.saysWhy);
    field.addEventListener('input', check);
    check();
  }

  const poll = part.querySelector('[data-needs-two]');
  if (poll) {
    const optionsOf = () => [...poll.querySelectorAll('[name="options"]')];
    const filled = () => optionsOf().map(({ value }) => value.trim()).filter(Boolean);
    const check = () => optionsOf()[0].setCustomValidity(filled().length < 2 ? poll.dataset.needsTwo : '');
    poll.addEventListener('input', check);
    check();
    // In JSON: an option may hold a comma.
    poll.addEventListener('htmx:configRequest', ({ detail }) => { detail.parameters.options = JSON.stringify(filled()); });
  }

  // The figures behind follow the thresholds.
  const settings = part.querySelector('#staff-settings');
  if (settings) {
    let isChanged = false;
    settings.addEventListener('htmx:afterRequest', ({ detail }) => { isChanged ||= detail.successful; });
    settings.addEventListener('close', () => {
      if (isChanged) window.htmx.ajax('GET', location.href, { source: part, target: part, swap: 'outerHTML show:none' });
    });
  }
}

dress(document.querySelector(PARTS) ?? document);
document.addEventListener('kotbo:added', ({ target }) => target.matches(PARTS) && dress(target));
