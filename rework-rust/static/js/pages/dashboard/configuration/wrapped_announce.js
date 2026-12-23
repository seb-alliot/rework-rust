// Where the bot announces the Wrapped (`public_pages.html`): each choice is saved
// as it is made.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const form = document.querySelector('[data-announces]');
const { enabled, channelId } = form.elements;
const search = document.getElementById('wrapped-channel');
let kept = { enabled: enabled.checked, channelId: channelId.value };
let isSaving = false;

function show() {
  enabled.checked = kept.enabled;
  channelId.value = kept.channelId;
  // What is written in its search follows.
  channelId.dispatchEvent(new Event('change'));
}

form.addEventListener('submit', (event) => event.preventDefault());
form.addEventListener('change', async ({ target }) => {
  if (isSaving || ![enabled, channelId].includes(target)) return;
  const patch = target === enabled ? { enabled: enabled.checked } : { channelId: channelId.value || null };
  isSaving = enabled.disabled = search.disabled = true;
  try {
    const { settings } = await send('PUT', form.dataset.announces, patch);
    kept = { enabled: settings.enabled, channelId: settings.channelId ?? '' };
  } catch {
    notices.error(form.dataset.failed);
  }
  show();
  isSaving = enabled.disabled = search.disabled = false;
});
