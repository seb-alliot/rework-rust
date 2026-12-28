// `moderation_sim.html`: the messages come in one by one, and the moderation judges each
// a moment later. Seen at once, already judged, nobody would see it act.
const EVERY = 620;
const JUDGED_AFTER = 480;

/** `play(level)` shows what that level does: again only when it is another one. */
export function moderationSim(root) {
  const sim = root.querySelector('[data-moderation-sim]');
  const lines = [...sim.querySelectorAll('[data-line]')];
  const caption = sim.querySelector('[data-caption]');
  const captions = JSON.parse(caption.dataset.captions);
  const now = new Date().toLocaleTimeString(document.documentElement.lang, { hour: '2-digit', minute: '2-digit' });
  for (const time of sim.querySelectorAll('[data-now]')) time.textContent = now;

  let level = null;
  let timers = [];

  function judge(line) {
    const isStruck = (line.dataset.levels ?? '').split(' ').includes(level);
    line.classList.toggle('is-struck', isStruck);
    if (isStruck) line.querySelector('[data-fate]').hidden = false;
  }

  function show(line) {
    line.hidden = false;
    sim.querySelector('[data-waiting]').hidden = true;
  }

  function start() {
    timers.forEach(clearTimeout);
    timers = [];
    sim.querySelector('[data-waiting]').hidden = false;
    for (const line of lines) {
      line.hidden = true;
      line.classList.remove('is-struck');
      const fate = line.querySelector('[data-fate]');
      if (fate) fate.hidden = true;
    }
    const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches;
    lines.forEach((line, at) => {
      if (isStill) {
        show(line);
        judge(line);
        return;
      }
      const shownAt = EVERY * (at + 1);
      timers.push(setTimeout(show, shownAt, line), setTimeout(judge, shownAt + JUDGED_AFTER, line));
    });
  }

  sim.querySelector('[data-replays]').addEventListener('click', start);

  return {
    play(next) {
      if (next === level) return;
      level = next;
      caption.textContent = captions[`onb_sim_caption_${level}`];
      start();
    },
  };
}
