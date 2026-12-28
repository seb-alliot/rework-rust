// The pages of the console about every server: they are read again when the bot
// joins or leaves one, and every `data-refresh` seconds, for what goes on
// without being said. Nothing is read for a page nobody looks at.
import { show } from 'kotbo/live-parts';
import { onPage } from 'kotbo/page';

const FIRST_WAIT = 2000;
const LONGEST_WAIT = 60_000;
/** Several servers may change together. */
const BETWEEN_UPDATES = 800;
const STALE_AFTER = 20_000;

onPage('[data-refresh]', (_, signal) => {
  let last = Date.now();
  let timer;
  let tries = 0;

  function soon() {
    timer ??= setTimeout(async () => {
      timer = undefined;
      last = Date.now();
      await show(location.href, { isAsked: false });
      if (!signal.aborted) plan();
    }, Math.max(0, BETWEEN_UPDATES - (Date.now() - last)));
  }

  let planned;
  /** The next reading: the page says itself how long to wait for it. */
  function plan() {
    clearTimeout(planned);
    planned = setTimeout(() => {
      if (document.hidden) plan();
      else soon();
    }, Number(document.querySelector('[data-refresh]').dataset.refresh) * 1000);
  }

  function connect() {
    if (signal.aborted) return;
    const socket = new WebSocket(`${location.origin.replace(/^http/, 'ws')}/api/dashboard/ws`);
    signal.addEventListener('abort', () => socket.close(), { once: true });
    socket.addEventListener('open', () => {
      if (tries) soon();
      tries = 0;
    });
    socket.addEventListener('message', ({ data }) => {
      try {
        if (JSON.parse(data).type === 'bot_guilds_changed') soon();
      } catch {
        // Not a message for a page.
      }
    });
    socket.addEventListener('close', () => {
      if (signal.aborted) return;
      tries += 1;
      setTimeout(connect, Math.min(LONGEST_WAIT, FIRST_WAIT * 2 ** (tries - 1)));
    });
  }

  connect();
  plan();
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden && Date.now() - last > STALE_AFTER) soon();
  }, { signal });
  signal.addEventListener('abort', () => {
    clearTimeout(timer);
    clearTimeout(planned);
  }, { once: true });
});
