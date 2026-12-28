// What adds the bot to a server: the addresses of its invitation, and the window that
// asks with which rights (`#bot-invite`).
import { filled } from 'kotbo/public-look';

const RIGHTS = { admin: '8', detailed: '1505284844791' };

/** Discord's own screen, which doesn't come back here. */
export function discordAddress(clientId, rights, id) {
  const asked = new URLSearchParams({ client_id: clientId, permissions: RIGHTS[rights], scope: 'bot applications.commands' });
  if (id) {
    asked.set('guild_id', id);
    asked.set('disable_guild_select', 'true');
  }
  return `https://discord.com/oauth2/authorize?${asked}`;
}

/** One click, Discord's screen, then back on the first steps: the bot sets the return. */
export function installAddress(id, rights) {
  const asked = new URLSearchParams({ return: '1', perms: rights });
  if (id) asked.set('guild_id', id);
  return `/api/public/invite?${asked}`;
}

/** Follows the window. `install(id, rights)` runs once the rights are picked; what is
 * given back opens it, for a server or for any. */
export function followInvitation(said, install) {
  const dialog = document.getElementById('bot-invite');
  const one = (name) => dialog.querySelector(`[data-${name}]`);
  const detailed = dialog.querySelector('[data-installs="detailed"]');
  let invited = null;

  function showDetailed(isShown) {
    one('detailed').hidden = !isShown;
    one('shows-detailed').hidden = isShown;
    one('knows-risks').checked = false;
    detailed.disabled = true;
  }

  one('knows-risks').addEventListener('change', ({ target }) => { detailed.disabled = !target.checked; });
  dialog.addEventListener('click', ({ target }) => {
    if (target.closest('[data-shows-detailed]')) showDetailed(true);
    else if (target.closest('[data-hides-detailed]')) showDetailed(false);
    const installs = target.closest('[data-installs]');
    if (!installs) return;
    dialog.close();
    install(invited?.id ?? null, installs.dataset.installs);
  });

  return (server) => {
    invited = server;
    document.getElementById('bot-invite-title').textContent = server ? filled(said.bim_title_guild, { guild: server.name }) : said.bim_title;
    showDetailed(false);
    dialog.showModal();
  };
}
