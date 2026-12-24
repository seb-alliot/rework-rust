// The windows of the linked channels: `_link_window.html`. A channel can't be linked with
// itself nor twice, and what will be linked is told before it is sent. A button that
// can't be sent yet says why once clicked. On the settings of a link, whether the bot has
// to keep which copy goes with which message.
import { notices } from 'kotbo/notices';

const ARROWS = { BOTH: '↔', SEND_ONLY: '→', RECEIVE_ONLY: '←' };
const KEEPERS = ['relayEdits', 'relayDeletes', 'relayReactions', 'relayPins'];

const made = (tag, textContent) => Object.assign(document.createElement(tag), { textContent });

/** Holds `button` back for `reason`, or lets it go without one. */
function explain(button, reason) {
  if (!button) return;
  if (reason) {
    button.setAttribute('aria-disabled', 'true');
    button.title = reason;
  } else {
    button.removeAttribute('aria-disabled');
    button.removeAttribute('title');
  }
}

function followNewLink(form) {
  const { sourceChannelId: source, ownerMode } = form.elements;
  for (const box of form.querySelectorAll('[data-picks-server]')) {
    const picker = box.closest('li').querySelector('select');
    if (!box.checked) picker.value = '';
    picker.disabled = !box.checked;
    for (const option of picker.options) option.disabled = option.hidden = Boolean(source.value) && option.dataset.own === source.value;
    if (picker.selectedOptions[0]?.disabled) picker.value = '';
  }
  const pickers = [...form.querySelectorAll('select[name="target"]:enabled')];
  const areAllPicked = pickers.every(({ value }) => value);
  const button = form.querySelector('#new-link-end button[type="submit"]');
  if (button) {
    button.disabled = !areAllPicked;
    explain(button, !source.value ? button.dataset.noSource : !pickers.length ? button.dataset.noServer : '');
  }
  const summary = form.querySelector('[data-link-summary]');
  summary.hidden = !source.value || !pickers.length || !areAllPicked;
  if (summary.hidden) return;
  const name = source.selectedOptions[0].textContent.trim();
  summary.replaceChildren(made('span', name), made('i', ARROWS[ownerMode.value]), ...pickers.map((picker, rank) => {
    const [option] = picker.selectedOptions;
    const channel = 'created' in option.dataset ? `${name} (${summary.dataset.created})` : option.textContent.trim();
    const told = made('span', `${rank ? '+ ' : ''}${channel} `);
    told.append(made('small', `(${picker.dataset.server})`));
    return told;
  }));
}

// Every channel the server wrote in a list, whose options change with the picked server.
const offered = new WeakMap();

function followAddition(form) {
  const { guildId: server, channelId: channel } = form.elements;
  if (!offered.has(channel)) offered.set(channel, [...channel.options]);
  const [none, ...channels] = offered.get(channel);
  const linked = new Set([...document.querySelectorAll('#link-config [data-place]')].map(({ dataset }) => dataset.place));
  const picked = channel.value;
  const left = channels.filter(({ value, dataset }) => dataset.server === server.value && !linked.has(`${dataset.server}:${value}`));
  channel.replaceChildren(none, ...left);
  channel.value = left.some(({ value }) => value === picked) ? picked : '';
  channel.disabled = !server.value;
  const button = form.querySelector('button[type="submit"]');
  explain(button, !server.value ? button.dataset.noServer : !channel.value ? button.dataset.noChannel : '');
}

function followContent(form) {
  const keeps = KEEPERS.some((name) => form.elements[name].checked);
  for (const notice of document.querySelectorAll('#link-config [data-copies-kept]')) notice.hidden = (notice.dataset.copiesKept === 'yes') !== keeps;
}

document.addEventListener('change', ({ target: { form } }) => {
  if (form?.matches('[data-link-form]')) followNewLink(form);
  if (form?.matches('[data-link-addition]')) followAddition(form);
  if (form?.id === 'link-content') followContent(form);
});
document.addEventListener('kotbo:added', ({ target }) => {
  target.querySelectorAll('[data-link-form]').forEach(followNewLink);
  target.querySelectorAll('[data-link-addition]').forEach(followAddition);
});

document.addEventListener('click', (event) => {
  const button = event.target.closest('.link-form button[aria-disabled="true"]');
  if (!button) return;
  event.preventDefault();
  event.stopPropagation();
  notices.info(button.title);
}, { capture: true });
