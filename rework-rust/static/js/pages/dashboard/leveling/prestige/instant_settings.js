// A setting written as soon as it is picked: `[data-patches="announceChannelId"]`,
// a checkbox or a select of a `[data-live-part][data-api]`, which is read again;
// `data-failed`, on the part: what to say when the bot refuses.
import { show } from 'kotbo/live-parts';
import { send } from 'kotbo/send';

/** Back to what the page was opened with. */
function revert(field) {
  if (field.type === 'checkbox') field.checked = field.defaultChecked;
  else for (const option of field.options) option.selected = option.defaultSelected;
}

document.addEventListener('change', async ({ target }) => {
  const name = target.dataset?.patches;
  if (!name) return;
  const part = target.closest('[data-live-part]');
  const value = target.type === 'checkbox' ? target.checked : target.value || null;
  target.disabled = true;
  try {
    await send('PATCH', `${part.dataset.api}/config`, { [name]: value });
  } catch {
    revert(target);
    alert(part.dataset.failed);
  }
  target.disabled = false;
  show(location.href, { isAsked: false });
});
