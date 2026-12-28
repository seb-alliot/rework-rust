// The bot arriving on a server, or leaving it, is said to every page open.
const AGAIN_AFTER = 5000;

/** Until `signal`: `onMove(guildId)` for each, `onReturn()` once the connection is back,
 * since what was said meanwhile is lost. */
export function followBotMoves({ onMove, onReturn }, signal) {
  const socket = new WebSocket(`${location.origin.replace(/^http/, 'ws')}/api/dashboard/ws`);
  let wasOpen = false;
  let waiting;
  signal.addEventListener('abort', () => {
    clearTimeout(waiting);
    socket.close();
  }, { once: true });
  socket.addEventListener('open', () => { wasOpen = true; }, { signal });
  socket.addEventListener('message', ({ data }) => {
    let told;
    try {
      told = JSON.parse(data);
    } catch {
      return;
    }
    if (told.type === 'bot_guilds_changed' && typeof told.guildId === 'string') onMove(told.guildId);
  }, { signal });
  socket.addEventListener('close', () => {
    waiting = setTimeout(() => {
      followBotMoves({ onMove, onReturn }, signal);
      if (wasOpen) onReturn();
    }, AGAIN_AFTER);
  }, { signal });
}
