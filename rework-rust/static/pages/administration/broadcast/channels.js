// Where the announcements go: the list of channels of a source follows the server
// picked, whose channels the page already knows. htmx sends the forms.
import { onPage } from 'kotbo/page';

const SOURCE = '.bc-source';

onPage('[data-broadcast]', (_, signal) => {
  function listChannels({ elements: { guildId, channelId } }) {
    const { followable } = JSON.parse(document.querySelector('[data-known]').dataset.known);
    const channels = followable[guildId.value] ?? [];
    channelId.replaceChildren(channelId.options[0], ...channels.map(({ id, name }) => new Option(name, id)));
    channelId.value = '';
  }

  function draw(form) {
    const { guildId, channelId } = form.elements;
    channelId.disabled = !guildId.value;
    form.querySelector('[data-saves-source]').disabled = !guildId.value || !channelId.value;
  }

  document.addEventListener('change', ({ target }) => {
    const form = target.closest(SOURCE);
    if (!form) return;
    if (target.name === 'guildId') listChannels(form);
    draw(form);
  }, { signal });

  /** Exchanges what the button that sends says with its `data-busy`. */
  function turnLabel(button) {
    if (!button?.dataset.busy) return;
    [button.textContent, button.dataset.busy] = [button.dataset.busy, button.textContent];
  }

  document.addEventListener('htmx:beforeRequest', ({ target, detail }) => {
    if (target.matches(SOURCE)) turnLabel(detail.requestConfig.triggeringEvent?.submitter);
  }, { signal });
  document.addEventListener('htmx:afterRequest', ({ target, detail }) => {
    if (target.matches(SOURCE)) {
      turnLabel(detail.requestConfig.triggeringEvent?.submitter);
      draw(target);
    } else if (target.matches('.bc-server-channel') && !detail.successful) {
      // It keeps the one the server has.
      target.reset();
    }
  }, { signal });

  const drawForms = (within) => within.querySelectorAll(SOURCE).forEach(draw);
  document.addEventListener('kotbo:replaced', ({ target }) => drawForms(target), { signal });
  drawForms(document);
});
