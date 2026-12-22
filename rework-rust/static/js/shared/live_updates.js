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

/** Calls `update` when the server of the page changes for one of `reasons`. */
export function followChanges(reasons, update) {
  const { guild } = document.body.dataset;
  let last = Date.now();
  let timer;
  let tries = 0;

  const soon = () => {
    timer ??= setTimeout(() => {
      timer = undefined;
      last = Date.now();
      update();
    }, Math.max(0, BETWEEN_UPDATES - (Date.now() - last)));
  };

  function connect() {
    const socket = new WebSocket(`${location.origin.replace(/^http/, 'ws')}/api/dashboard/ws`);
    socket.addEventListener('open', () => {
      if (tries) soon();
      tries = 0;
    });
    socket.addEventListener('message', ({ data }) => {
      let said;
      try {
        said = JSON.parse(data);
      } catch {
        return;
      }
      if (said.type === 'dashboard_state_changed' && said.guildId === guild && reasons.includes(said.reason)) soon();
      // What else is said, for a page that follows it: a ticket's new message.
      if (said.guildId === guild) document.dispatchEvent(new CustomEvent('kotbo:said', { detail: said }));
    });
    socket.addEventListener('close', () => {
      tries += 1;
      setTimeout(connect, Math.min(LONGEST_WAIT, FIRST_WAIT * 2 ** (tries - 1)));
    });
  }
  connect();

  document.addEventListener('visibilitychange', () => {
    if (!document.hidden && Date.now() - last > STALE_AFTER) soon();
  });
  setInterval(() => document.hidden || soon(), ANYWAY_EVERY);
}
