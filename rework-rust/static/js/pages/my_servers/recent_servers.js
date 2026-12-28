// The servers the member opened last, kept by the browser: they come first.
const RECENT_KEY = 'kotbo_servers_recent';
const MOST_RECENT = 8;

function readRecents() {
  try {
    const saved = JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]');
    if (Array.isArray(saved)) return saved.filter((id) => typeof id === 'string');
  } catch {
    // Unreadable: Discord's order is kept.
  }
  return [];
}

/** `servers` with those opened last first, the others in the order they came. */
export function byRecent(servers) {
  const recents = readRecents();
  const rank = ({ id }) => (recents.includes(id) ? recents.indexOf(id) : recents.length);
  return [...servers].sort((a, b) => rank(a) - rank(b));
}

export function remember(id) {
  const recents = [id, ...readRecents().filter((other) => other !== id)].slice(0, MOST_RECENT);
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(recents));
    // The Svelte dashboard opens on the same server.
    localStorage.setItem('kotbo_guild_id', id);
  } catch {
    // The order is only a comfort.
  }
}
