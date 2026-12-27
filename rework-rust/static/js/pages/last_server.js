// `/`, or a page without its server (`/billing`): opens it in the server the browser
// opened last, under the same keys as the Svelte dashboard. `?guild=` asks for one; `?guild_id=` comes with a bot just
// added, which may take a few seconds to be there.
const GUILD_KEY = 'kotbo_guild_id';
const PENDING_KEY = 'kotbo_pending_guild_id';
const FORMER_TOKEN_KEY = 'kotbo_token';
const MOST_TRIES = 5;
const ASK_EVERY = 1200;
const GUILD_ID = /^\d{17,20}$/;

const page = document.querySelector('.last-server');
const isGuild = (id) => typeof id === 'string' && GUILD_ID.test(id);
const wait = (delay) => new Promise((resolve) => { setTimeout(resolve, delay); });

const asked = new URLSearchParams(location.search);
const added = asked.get('guild_id');
const wanted = asked.get('guild') ?? added;
for (const name of ['guild', 'guild_id', 'token']) asked.delete(name);
/** What else the address says goes on to the server's page, without the server it may already name. */
const rest = `${location.pathname.replace(/^\/dashboard\/\d{17,20}(?=\/|$)/, '').replace(/\/$/, '')}${asked.size ? `?${asked}` : ''}${location.hash}`;

if (isGuild(wanted)) {
  localStorage.setItem(GUILD_KEY, wanted);
  if (isGuild(added)) sessionStorage.setItem(PENDING_KEY, added);
}

/** Moves the token of the former sign-in to a session. Whether there was one. */
async function migrate() {
  const token = localStorage.getItem(FORMER_TOKEN_KEY);
  localStorage.removeItem(FORMER_TOKEN_KEY);
  if (!token) return false;
  await fetch('/api/auth/migrate', { method: 'POST', headers: { Authorization: `Bearer ${token}` } }).catch(() => {});
  return true;
}

async function guildsNow() {
  const response = await fetch('/api/user/guilds', { headers: { Accept: 'application/json' } });
  const answer = await response.json();
  return (answer?.guilds ?? []).filter(({ botPresent }) => botPresent).map(({ id }) => id);
}

/** The servers the member opens, once the one just added is among them or late. */
async function guildsWith(pending) {
  let guilds = JSON.parse(page.dataset.guilds);
  for (let tries = 0; pending && !guilds.includes(pending) && tries < MOST_TRIES; tries += 1) {
    await wait(ASK_EVERY);
    guilds = await guildsNow().catch(() => guilds);
  }
  return guilds;
}

function open(id) {
  localStorage.setItem(GUILD_KEY, id);
  // A server picked ends the visit of the main one from the staff's.
  sessionStorage.removeItem('kotbo_team_return');
  const next = `/dashboard/${id}${rest}`;
  // Already there: this page came from a cache, and would only open itself again.
  if (next !== `${location.pathname}${location.search}${location.hash}`) location.replace(next);
}

async function go() {
  if (await migrate()) return location.reload();
  if (page.dataset.signedIn !== 'true') return location.replace(rest ? `/login?returnTo=${encodeURIComponent(rest)}` : '/login');
  const pending = sessionStorage.getItem(PENDING_KEY);
  const guilds = await guildsWith(pending);
  sessionStorage.removeItem(PENDING_KEY);
  if (!guilds.length) {
    localStorage.removeItem(GUILD_KEY);
    return location.replace('/me');
  }
  return open([pending, localStorage.getItem(GUILD_KEY)].find((id) => guilds.includes(id)) ?? guilds[0]);
}

go();
