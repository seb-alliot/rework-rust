// The roles given alone: the three rules at the top follow the form, and the
// role of the tag is written in the protection of the server too, which reads
// its own.
import { send } from 'kotbo/send';

const form = document.getElementById('welcome-auto-roles');
const rules = form.querySelector('.welcome-rules');
const { on, off } = rules.dataset;
const field = (name) => form.elements[name];
const picked = (name) => field(name).value;
const named = (name) => (picked(name) ? field(name).selectedOptions[0]?.textContent.trim() : '');

function say(rule, isOn, role) {
  const said = rules.querySelector(`[data-rule="${rule}"] b`);
  said.textContent = isOn ? role || on : off;
  said.classList.toggle('is-on', isOn);
}

function draw() {
  const givesForTag = field('tagAutoRoleEnabled').checked;
  const scansStatuses = field('statusScanEnabled').checked;
  say('join', Boolean(picked('joinRoleId')), named('joinRoleId'));
  say('tag', givesForTag && Boolean(picked('tagAutoRoleId')), named('tagAutoRoleId'));
  // Without a role of its own, the status gives that of the tag.
  say('status', scansStatuses, named('statusScanRoleId') || named('tagAutoRoleId'));
  form.querySelector('[data-rescan]').hidden = !givesForTag && !scansStatuses;
}

form.addEventListener('input', draw);
form.addEventListener('change', draw);

// A member who can't set the protection saves the rest all the same.
form.addEventListener('kotbo:written', async (event) => {
  if (event.target !== form) return;
  event.preventDefault();
  const body = { tagRoleEnabled: field('tagAutoRoleEnabled').checked, tagRoleId: picked('tagAutoRoleId') || null };
  await send('PATCH', form.dataset.shield, body).catch(() => null);
  location.reload();
});
