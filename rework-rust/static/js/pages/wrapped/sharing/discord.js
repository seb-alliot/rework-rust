// « Envoyer sur Discord » (`components/wrapped/discord.html`). What is sent holds the
// link of the public page: a Wrapped that isn't public yet becomes so, which the
// member accepts first.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { told } from 'kotbo/wrapped-texts';

const ADDRESS = '/api/user/wrapped/share/discord';
const dialog = document.getElementById('wrapped-discord');
const form = dialog.querySelector('form');
const { server, channel, message, consent } = form.elements;
const one = (name) => dialog.querySelector(`[data-${name}]`);

let sharing = null;
let kind = 'member';
/** `null` while choosing, else `channel`, `webhook` or `dm`. */
let way = null;
let targets = null;
/** `loading`, `failed`, `none` or `ready`. */
let targetsState = 'loading';
let isBusy = false;
let isSent = false;

const needsPublic = () => !sharing.isPublic(kind);
const isBlocked = () => kind === 'server' && needsPublic() && !sharing.canManageVisibility;
const isReady = () => !isBlocked() && (!needsPublic() || consent.checked) && (way !== 'channel' || Boolean(channel.value));

function show() {
  const view = isSent ? 'sent' : way ? 'send' : 'choose';
  for (const part of dialog.querySelectorAll('[data-view]')) part.hidden = part.dataset.view !== view;
  dialog.querySelector('.modal__description').hidden = view !== 'choose';
  dialog.querySelector('[data-way="webhook"]').hidden = targets?.webhookEnabled === false;

  const asked = isBlocked() ? 'blocked' : needsPublic() ? 'asked' : '';
  for (const part of form.querySelectorAll('[data-for]')) {
    const { for: ways, targets: state, consent: wanted } = part.dataset;
    part.hidden = !ways.split(' ').includes(way) || (way === 'channel' && state !== targetsState) || (wanted !== undefined && wanted !== asked);
  }
  one('consent-text').textContent = told(kind === 'member' ? 'wr_dc_confirm_member' : 'wr_dc_confirm_server');
  for (const button of form.querySelectorAll('[type="submit"]')) {
    button.disabled = isBusy || !isReady();
    button.toggleAttribute('aria-busy', isBusy);
  }

  const written = message.value.trim();
  one('message-length').textContent = `${message.value.length} / ${message.maxLength}`;
  one('preview-message').textContent = written;
  one('preview-message').hidden = !written;
  one('preview-link').textContent = kind === 'server' ? `${location.origin}/w/s/${sharing.guildId}` : sharing.link(kind) || `${location.origin}/w/…`;
}

function showChannels() {
  const target = targets.guilds.find(({ id }) => id === server.value);
  one('target-icon').hidden = !target?.iconUrl;
  if (target?.iconUrl) one('target-icon').src = target.iconUrl;
  channel.replaceChildren(...(target?.channels ?? []).map(({ id, name, announcement }) => new Option(`${announcement ? '📢' : '#'} ${name}`, id)));
}

/** Read once for the page. */
async function loadTargets() {
  if (targets) return;
  targetsState = 'loading';
  show();
  try {
    const response = await fetch(`${ADDRESS}/targets`, { headers: { Accept: 'application/json' } });
    if (!response.ok) throw new Error(`${ADDRESS}/targets: ${response.status}`);
    targets = await response.json();
    targetsState = targets.guilds.length ? 'ready' : 'none';
    server.replaceChildren(...targets.guilds.map(({ id, name }) => new Option(name, id)));
    if (targets.guilds.some(({ id }) => id === sharing.guildId)) server.value = sharing.guildId;
    showChannels();
  } catch {
    targets = null;
    targetsState = 'failed';
  }
  show();
}

/** `sharing`: a `Sharing` of `sharing.js`; `wanted`: `member` or `server`. */
export function openSending(from, wanted) {
  sharing = from;
  kind = wanted;
  way = null;
  isSent = false;
  consent.checked = false;
  one('send-error').hidden = true;
  show();
  dialog.showModal();
  loadTargets();
}

/** What a way sends, with the address of the message when Discord gives one. */
const SENDS = {
  async channel(about) {
    const { messageUrl } = await send('POST', `${ADDRESS}/send`, { ...about, targetGuildId: server.value, channelId: channel.value, message: message.value.trim() || undefined });
    return { said: told('wr_dc_sent'), messageUrl };
  },
  async dm(about) {
    await send('POST', `${ADDRESS}/dm`, about);
    return { said: told('wr_dc_sent_dm') };
  },
  /** Discord asks for the server and the channel itself, then comes back here. */
  async webhook({ confirmPublic, ...about }) {
    const asked = new URLSearchParams(about);
    if (message.value.trim()) asked.set('message', message.value.trim());
    if (confirmPublic) asked.set('confirmPublic', '1');
    const response = await fetch(`${ADDRESS}/webhook/start?${asked}`, { headers: { Accept: 'application/json' } });
    const answer = await response.json().catch(() => null);
    if (!response.ok) throw Object.assign(new Error(`webhook: ${response.status}`), { code: answer?.code });
    location.assign(answer.url);
    return null;
  },
};

form.addEventListener('submit', async (event) => {
  event.preventDefault();
  if (isBusy || !isReady()) return;
  isBusy = true;
  one('send-error').hidden = true;
  show();
  try {
    const about = { kind, guildId: sharing.guildId, confirmPublic: needsPublic() ? true : undefined };
    if (kind === 'server' && needsPublic()) await sharing.publish('server', true);
    const sent = await SENDS[way](about);
    if (sent) {
      isSent = true;
      one('sent-text').textContent = sent.said;
      one('sent-link').hidden = !sent.messageUrl;
      if (sent.messageUrl) one('sent-link').href = sent.messageUrl;
      notices.success(sent.said);
    }
  } catch ({ code }) {
    one('send-error').textContent = told(`wr_dc_err_${code}`) ?? told('wr_dc_err_unknown');
    one('send-error').hidden = false;
  } finally {
    isBusy = false;
    show();
  }
});

form.addEventListener('input', ({ target }) => {
  if (target === server) showChannels();
  show();
});
one('discord-back').addEventListener('click', () => {
  way = null;
  show();
});
one('targets-retry').addEventListener('click', loadTargets);
for (const button of dialog.querySelectorAll('[data-way]')) {
  button.addEventListener('click', () => {
    ({ way } = button.dataset);
    one('send-error').hidden = true;
    show();
    if (way === 'channel') loadTargets();
  });
}
