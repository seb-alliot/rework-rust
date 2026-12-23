// The settings of the identity check. They belong to a module of their own, whose
// route closes with it: it is turned on before they are written, off after.
import { bodyOf, markSaved } from 'kotbo/actions';
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const form = document.getElementById('identity-form');
const { module, settings } = form.dataset;
const { verificationEnabled: enabled, verificationMode: mode, verificationChannelId: channel, verificationEmbedColor: color } = form.elements;
const picker = form.querySelector('[data-picks-color]');
const deploys = form.querySelector('[data-deploys]');

const isRunning = () => 'moduleOn' in form.dataset;
async function turn(isOn) {
  await send('PUT', module, { status: isOn ? 'active' : 'inactive' });
  form.toggleAttribute('data-module-on', isOn);
}

form.addEventListener('submit', async (event) => {
  event.preventDefault();
  const body = bodyOf(form);
  // 0 stands for none.
  for (const field of form.querySelectorAll('[data-zero-null]')) if (body[field.name] === 0) body[field.name] = null;
  const buttons = form.querySelectorAll('.save-bar button');
  for (const button of buttons) button.disabled = true;
  try {
    if (body.verificationEnabled && !isRunning()) await turn(true);
    if (isRunning()) await send('PATCH', settings, body);
    if (!body.verificationEnabled && isRunning()) await turn(false);
    markSaved(form);
    form.dispatchEvent(new CustomEvent('kotbo:written', { bubbles: true, cancelable: true }));
  } catch ({ reason }) {
    notices.error(typeof reason === 'string' ? reason : document.body.dataset.saveFailed);
  } finally {
    for (const button of buttons) button.disabled = false;
    form.dispatchEvent(new Event('change', { bubbles: true }));
  }
});

/** The message can be posted once there is a channel for it. */
function showDeploy() {
  deploys.hidden = !(enabled.checked && mode.value === 'EMBED' && channel.value);
  deploys.querySelector('button').dataset.body = JSON.stringify({ channelId: channel.value });
}
form.addEventListener('change', showDeploy);
showDeploy();

picker.addEventListener('input', () => { color.value = picker.value; });
color.addEventListener('input', () => { if (color.validity.valid) picker.value = color.value; });
