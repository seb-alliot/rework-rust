// The settings of the identity check, drawn again once saved: the color, picked or
// written, and the button that posts the message, once there is a channel for it.
const formOf = (target) => target.closest?.('#identity-form');

function showDeploy() {
  const form = document.getElementById('identity-form');
  if (!form) return;
  const { verificationEnabled: enabled, verificationMode: mode, verificationChannelId: channel } = form.elements;
  form.querySelector('[data-deploys]').hidden = !(enabled.checked && mode.value === 'EMBED' && channel.value);
}

document.addEventListener('change', ({ target }) => { if (formOf(target)) showDeploy(); });
document.addEventListener('kotbo:added', showDeploy);
showDeploy();

document.addEventListener('input', ({ target }) => {
  const form = formOf(target);
  if (!form) return;
  const picker = form.querySelector('[data-picks-color]');
  const color = form.elements.verificationEmbedColor;
  if (target === picker) color.value = picker.value;
  else if (target === color && color.validity.valid) picker.value = color.value;
});
