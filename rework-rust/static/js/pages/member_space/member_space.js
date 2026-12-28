// The member's own space: `pages/member_space.html`. Every list is read apart: one the
// bot doesn't give leaves the others usable.
import { onPage } from 'kotbo/page';
import { openPage } from 'kotbo/show';
import { showBirthdays } from './birthdays.js';
import { partsOf } from './page_parts.js';
import { showPublicProfile } from './public_profile.js';
import { showSites } from './sites.js';
import { showTickets } from './tickets.js';
import { showTournaments } from './tournaments.js';

const GUILD_KEY = 'kotbo_guild_id';

onPage('.me', (page) => {
  // The bar names the server opened last, which only the browser knows.
  const { guild } = page.dataset;
  const kept = localStorage.getItem(GUILD_KEY);
  const isAsked = new URLSearchParams(location.search).has('guild');
  if (guild && !isAsked && kept !== guild && JSON.parse(page.dataset.openGuilds).includes(kept)) {
    openPage(`/me?guild=${kept}`, { replaces: true });
    return;
  }

  const parts = partsOf(page);
  showPublicProfile(parts);
  showTickets(parts);
  // A section the bot doesn't give stays hidden: the rest is still usable.
  for (const show of [showBirthdays, showTournaments, showSites]) show(parts).catch(() => {});
});
