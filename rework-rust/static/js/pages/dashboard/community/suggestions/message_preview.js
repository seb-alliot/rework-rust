// The public message as it will be on Discord, for each status, as the settings
// are edited (`suggestionMessage.ts` of the bot).
import { markdownOf } from 'kotbo/markdown';

const COLORS = { PENDING: '#FE75C2', APPROVED: '#57F287', IN_PROGRESS: '#FEE75C', REJECTED: '#ED4245', IMPLEMENTED: '#5865F2' };

function start(box) {
  const { labels, content, response, up, down } = JSON.parse(box.dataset.suggestionPreview);
  const { form } = box.querySelector('[name="preview-status"]');
  const embed = box.querySelector('.discord-embed-preview');
  const body = box.querySelector('.discord-embed-preview__body');

  function draw() {
    const status = form.elements['preview-status'].value;
    const isOpen = status === 'PENDING' || (form.elements.voteWhileApproved.checked && ['APPROVED', 'IN_PROGRESS'].includes(status));
    const lines = [
      content,
      '',
      `**${labels.statusField}** : ${labels.status[status]}`,
      `**${isOpen ? labels.votesField : labels.finalVotesField}** : ${labels.votesValue.replace('{up}', up).replace('{down}', down)}`,
    ];
    if (status !== 'PENDING') lines.push(`**${labels.responseField}** : ${response}`);
    body.replaceChildren(markdownOf(lines.join('\n')));
    embed.style.setProperty('--embed-color', COLORS[status]);
    for (const button of box.querySelectorAll('.discord-button-message-preview__button')) button.classList.toggle('discord-button-message-preview__button--disabled', !isOpen);
  }

  form.addEventListener('change', draw);
  draw();
}

const startAll = (within) => within.querySelectorAll('[data-suggestion-preview]').forEach(start);
startAll(document);
// A part of the page drawn again.
document.addEventListener('kotbo:replaced', ({ target }) => startAll(target));
