// The member's own space: `pages/member_space.html`. htmx asks for its sections.
import { onPage } from 'kotbo/page';
import { openPage } from 'kotbo/show';
import './birthdays.js';
import './notice_line.js';
import './public_profile.js';
import './tickets.js';

const GUILD_KEY = 'kotbo_guild_id';

onPage('.me', (page) => {
  const { guild, openGuilds } = page.dataset;
  // The bar names the server opened last, which only the browser knows.
  const kept = localStorage.getItem(GUILD_KEY);
  const isAsked = new URLSearchParams(location.search).has('guild');
  if (!guild || isAsked || kept === guild || !JSON.parse(openGuilds).includes(kept)) return;
  // htmx hasn't read this page yet: its sections are asked for by the next one.
  for (const section of page.querySelectorAll('[hx-trigger="load"]')) section.removeAttribute('hx-get');
  openPage(`/me?guild=${kept}`, { replaces: true });
});
