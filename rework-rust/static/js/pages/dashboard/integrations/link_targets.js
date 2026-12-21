// The servers to link: picking a channel puts its server in what the form sends.
// `new` asks the bot to create the channel.
const form = document.querySelector('[data-link-form]');

function update() {
  const { sourceChannelId, ownerMode } = form.elements;
  for (const picker of form.querySelectorAll('[data-target-of]')) {
    for (const option of picker.options) option.disabled = Boolean(option.value) && option.value === sourceChannelId.value;
    if (picker.selectedOptions[0]?.disabled) picker.value = '';
    const target = picker.parentElement.querySelector('[data-item]');
    const field = (name) => target.querySelector(`[name="${name}"]`);
    target.disabled = !picker.value;
    field('createChannel').checked = picker.value === 'new';
    field('channelId').value = picker.value === 'new' ? '' : picker.value;
    // A channel that only sends needs others that only receive.
    field('mode').value = ownerMode.value === 'SEND_ONLY' ? 'RECEIVE_ONLY' : 'BOTH';
  }
}

form?.addEventListener('change', update);
if (form) update();
