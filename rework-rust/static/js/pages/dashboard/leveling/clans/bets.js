// The bets of the clans: `components/clans/bets.html`.
//   [data-no-managers]   shown while no role settles the bets
//   [data-clears]        clears the debt of that member, from its window; with
//                        `[data-engaged]` checked, what is still staked too
//   [data-needs-engaged] nothing is owed for good: that box has to be checked
import { show } from 'kotbo/live-parts';
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const language = document.documentElement.lang;

document.addEventListener('change', ({ target }) => {
  if (target.name === 'betResolverRoleIds') {
    document.querySelector('[data-no-managers]').hidden = target.selectedOptions.length > 0;
  } else if (target.matches('[data-engaged]')) {
    const clears = target.closest('dialog').querySelector('[data-needs-engaged]');
    if (clears) clears.disabled = !target.checked;
  }
});

document.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-clears]');
  if (!button) return;
  const dialog = button.closest('dialog');
  const { api, drawn } = button.closest('[data-live-part]').dataset;
  const text = JSON.parse(drawn);
  const withEngaged = dialog.querySelector('[data-engaged]')?.checked;
  button.disabled = true;
  try {
    const answer = await send('DELETE', `${api}/${button.dataset.clears}${withEngaged ? '?engaged=1' : ''}`);
    dialog.close();
    // What stays owed is what the bot says, not what the page showed.
    const left = answer?.remaining ?? 0;
    notices.success(left > 0 ? text.clan_bets_debt_cleared_partial.replace('{amount}', left.toLocaleString(language)) : text.clan_bets_debt_cleared);
    show(location.href, { isAsked: false });
  } catch (error) {
    button.disabled = false;
    notices.error((typeof error.reason === 'string' && error.reason) || document.body.dataset.saveFailed);
  }
});
