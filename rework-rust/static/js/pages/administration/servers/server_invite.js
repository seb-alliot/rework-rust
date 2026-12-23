// Opens an invitation to a server, made by the bot:
//   <button data-invites="…">   the id of the server
// `data-no-invite` and `data-invite-failed`, on it or around it: what to say when
// the bot can't make one, and when it failed without saying why.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

document.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-invites]');
  if (!button) return;
  const { noInvite, inviteFailed } = button.closest('[data-no-invite]').dataset;
  button.disabled = true;
  try {
    const answer = await send('POST', `/api/admin/guilds/${button.dataset.invites}/invite`);
    if (answer?.url) window.open(answer.url, '_blank', 'noopener');
    else notices.error(noInvite);
  } catch ({ reason }) {
    notices.error(reason ?? inviteFailed);
  }
  button.disabled = false;
});
