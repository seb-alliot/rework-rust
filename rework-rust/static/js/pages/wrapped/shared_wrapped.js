// `/w/{token}` and `/w/s/{guild_id}` (`pages/wrapped.html`): reads the Wrapped a
// member shares, or a server opens to everyone, then plays it.
import { filled, openShell } from 'kotbo/public-look';
import { read } from 'kotbo/read';
import { shineUnderPointer } from 'kotbo/wrapped-art';
import { openExperience } from 'kotbo/wrapped-experience';

const root = document.querySelector('[data-wrapped]');
const { mode, key } = root.dataset;
const part = (name) => root.querySelector(`[data-wrapped-${name}]`);
const isServer = mode === 'server';
const address = `/api/public/wrapped/${isServer ? 'server' : 'share'}/${encodeURIComponent(key)}`;

function showState(state) {
  for (const one of root.querySelectorAll('[data-wrapped-state]')) one.hidden = one.dataset.wrappedState !== state;
}

/** What the page says instead of a Wrapped. */
function stateOf({ code, status }) {
  if (code === 'wrapped_locked') return 'locked';
  return [403, 404, 410].includes(status) ? 'not_found' : 'error';
}

function announce({ guild, subject }) {
  const name = subject?.displayName;
  part('face').hidden = !subject?.avatarUrl;
  if (subject?.avatarUrl) part('face').src = subject.avatarUrl;
  part('guild').textContent = guild.name;
  part('name').textContent = name ?? guild.name;
  part('note').hidden = !name;
  part('note').textContent = name ? filled(part('note').dataset.words, { name }) : '';
}

async function load() {
  showState('loading');
  let snapshot;
  try {
    ({ snapshot } = await read(address));
    if (!snapshot?.guild) throw new Error('a Wrapped without its server');
  } catch (failure) {
    showState(stateOf(failure));
    return;
  }
  announce(snapshot);
  const { guild } = snapshot;
  openShell(root.querySelector('[data-public-shell]'), { serverId: guild.id, guildName: guild.name, guildIcon: guild.iconUrl });
  part('launch').onclick = () => {
    part('card').hidden = true;
    openExperience(part('stage'), {
      kind: isServer ? 'server' : 'member',
      snapshot,
      sourceOf: () => (isServer ? { guildId: guild.id } : { token: key }),
      onExit() {
        part('card').hidden = false;
        part('launch').focus();
      },
    });
  };
  showState('ready');
}

part('retry').addEventListener('click', load);

shineUnderPointer();

// A link that can't exist is already said so by the page.
if (mode !== 'none') load();
