// The two forms of the tab, automatic threads and panels: saving one while the other has
// edits leaves the page as it is, its list being put right here.
import { isEdited } from 'kotbo/actions';

const forms = [...document.querySelectorAll('#auto-thread, #thread-panel')];

document.addEventListener('kotbo:written', (event) => {
  const { target: form, detail } = event;
  if (detail.goesTo || !forms.includes(form) || !forms.some((other) => other !== form && isEdited(other))) return;
  event.preventDefault();
  const { channelId, name, enabled } = form.elements;
  const state = enabled.closest('label').querySelector('[data-when]:not([hidden])').textContent;
  const shown = document.querySelector(`#${form.id === 'auto-thread' ? 'config' : 'panel'}-picker`).selectedOptions[0];
  shown.text = [channelId.selectedOptions[0].text, name.value, state].join(' · ');
});
