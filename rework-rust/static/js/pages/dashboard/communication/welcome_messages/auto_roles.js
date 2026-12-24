// The roles given alone: the three rules at the top follow the form.
const FORM = 'welcome-auto-roles';

function draw(form) {
  const rules = form.querySelector('.welcome-rules');
  const { on, off } = rules.dataset;
  const field = (name) => form.elements[name];
  const picked = (name) => field(name).value;
  const named = (name) => (picked(name) ? field(name).selectedOptions[0]?.textContent.trim() : '');
  const say = (rule, isOn, role) => {
    const said = rules.querySelector(`[data-rule="${rule}"] b`);
    said.textContent = isOn ? role || on : off;
    said.classList.toggle('is-on', isOn);
  };
  const givesForTag = field('tagAutoRoleEnabled').checked;
  const scansStatuses = field('statusScanEnabled').checked;
  say('join', Boolean(picked('joinRoleId')), named('joinRoleId'));
  say('tag', givesForTag && Boolean(picked('tagAutoRoleId')), named('tagAutoRoleId'));
  // Without a role of its own, the status gives that of the tag.
  say('status', scansStatuses, named('statusScanRoleId') || named('tagAutoRoleId'));
  form.querySelector('[data-rescan]').hidden = !givesForTag && !scansStatuses;
}

for (const type of ['input', 'change']) {
  document.addEventListener(type, ({ target }) => {
    const form = target.closest('form');
    if (form?.id === FORM) draw(form);
  });
}
