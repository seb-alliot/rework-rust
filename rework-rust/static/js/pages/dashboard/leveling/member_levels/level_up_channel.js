// A channel made for the announcements is saved at once by the bot: the page is
// opened again, unless the member would lose what they wrote. It is then shown in
// place.
import { isEdited } from 'kotbo/actions';

document.addEventListener('kotbo:written', (event) => {
  if (!event.target.matches('[data-makes-channel]')) return;
  const form = document.querySelector('form[data-guards]');
  if (!isEdited(form)) return;
  event.preventDefault();
  const { channelId, name, levelUpMessage } = event.detail.answer;
  const said = document.querySelector('[data-channel-made]');
  if (said) said.querySelector('[data-said]').textContent = said.dataset.channelMade.replace('{channel}', `#${name}`);
  const select = form.querySelector('select[name="levelUpChannelId"]');
  if (select) {
    select.add(new Option(`#${name}`, channelId, true, true));
    select.dispatchEvent(new Event('change', { bubbles: true }));
    const message = form.elements.levelUpMessage;
    if (!message.value.trim()) message.value = levelUpMessage ?? '';
    form.querySelector('[data-channel-gone]')?.remove();
  }
  (event.target.closest('.level-create') ?? event.target).remove();
});
