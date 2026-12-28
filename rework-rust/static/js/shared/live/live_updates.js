// What changes on the server while a page is open: the bot says it on a
// WebSocket. What was said while the connection or the page slept is lost: the
// page is then brought up to date when it comes back. Each thing said of the
// server is sent as `kotbo:said` on the document too.
const FIRST_WAIT = 2000;
const LONGEST_WAIT = 60_000;
/** Several changes often come together. */
const BETWEEN_UPDATES = 2000;
/** The changes made on Discord are not always said. */
const ANYWAY_EVERY = 120_000;
const STALE_AFTER = 20_000;

/** Those who follow the server: `{ reasons, soon }`. One connection serves them all. */
const followers = [];
let isConnected = false;

function connect(tries = 0) {
  const { guild } = document.body.dataset;
  const socket = new WebSocket(`${location.origin.replace(/^http/, 'ws')}/api/dashboard/ws`);
  let failures = tries;
  socket.addEventListener('open', () => {
    if (failures) for (const { soon } of followers) soon();
    failures = 0;
  });
  socket.addEventListener('message', ({ data }) => {
    let said;
    try {
      said = JSON.parse(data);
    } catch {
      return;
    }
    if (said.guildId !== guild) return;
    if (said.type === 'dashboard_state_changed') {
      for (const { reasons, soon } of followers) if (reasons.includes(said.reason)) soon();
    }
    // What else is said, for a page that follows it: a ticket's new message.
    document.dispatchEvent(new CustomEvent('kotbo:said', { detail: said }));
  });
  socket.addEventListener('close', () => {
    failures += 1;
    setTimeout(connect, Math.min(LONGEST_WAIT, FIRST_WAIT * 2 ** (failures - 1)), failures);
  });
}

/**
 * Calls `update` when the server of the page changes for one of `reasons`, and every
 * `anywayEvery` milliseconds while the page is looked at; until `signal`, if any.
 */
export function followChanges(reasons, update, { anywayEvery = ANYWAY_EVERY, signal } = {}) {
  let last = Date.now();
  let timer;

  const soon = () => {
    timer ??= setTimeout(() => {
      timer = undefined;
      last = Date.now();
      update();
    }, Math.max(0, BETWEEN_UPDATES - (Date.now() - last)));
  };

  const follower = { reasons, soon };
  followers.push(follower);
  if (!isConnected) connect();
  isConnected = true;

  document.addEventListener('visibilitychange', () => {
    if (!document.hidden && Date.now() - last > STALE_AFTER) soon();
  }, { signal });
  const anyway = setInterval(() => document.hidden || soon(), anywayEvery);
  signal?.addEventListener('abort', () => {
    followers.splice(followers.indexOf(follower), 1);
    clearTimeout(timer);
    clearInterval(anyway);
  }, { once: true });
}
