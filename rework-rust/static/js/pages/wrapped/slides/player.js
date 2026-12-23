// The player of a Wrapped's slides, over the whole screen: they go on by
// themselves, or with a tap, the arrows, the keyboard. A long press or the
// space bar holds them, a swipe down or Escape closes.
import { copyOf, isCalm, told } from 'kotbo/wrapped-texts';
import { controlSound, listeningPlan } from 'kotbo/wrapped-sound';
import { barProgress, nextIndex, prevIndex, slideDuration, swipeCloses, tapDirection } from 'kotbo/wrapped-stories';

/** The ink of the controls, by the color of the slide. */
const INKS = { violet: '#b9a2ff', blue: '#6aa8ff', green: '#3ee8a0', rose: '#ff72a6', orange: '#ffab52', cyan: '#33e6f7' };
const CLOSES_IN = 460;
const LEAVES_IN = 760;
const HOLDS_AFTER = 230;
/** After the answer to the question, the slide stays at most for what is left. */
const READ_AFTER_ANSWER = 2500;

// ---- Slow devices get lighter effects (`.wr-lite`) ----
const lighten = () => document.documentElement.classList.add('wr-lite');
if ((navigator.deviceMemory ?? 8) <= 4 || (navigator.hardwareConcurrency ?? 8) <= 4) lighten();

/** Calls `onSlow` once 12 frames out of 60 are late. */
function frameMeter(onSlow) {
  let frames = 0;
  let slow = 0;
  return (elapsed) => {
    // A tab left for a while isn't a slow device.
    if (elapsed > 500) return;
    if (elapsed > 40) slow += 1;
    if (slow === 12) onSlow();
    frames += 1;
    if (frames === 60) frames = slow = 0;
  };
}

const isControl = (target) => target instanceof Element && Boolean(target.closest('button, a, input, [role="button"]'));

/**
 * Plays `story` in `holder`. `audio`: a `WrappedAudio`, which goes on after the
 * player. `who` and `logo`: told at the top. `render(holder, item, unlock)`
 * fills a slide. `isHeld()`: something is open over the player. `onShare(index)`
 * is left out when nothing can be shared.
 * Gives back `finishAudio()` and `remove()`.
 */
export function playStory(holder, { story, audio, who, logo, render, isHeld, onFinish, onClose, onShare }) {
  const { items, route } = story;
  const overlay = copyOf('player');
  const part = (name) => overlay.querySelector(`[data-player="${name}"]`);
  const stage = part('stage');
  const scene = part('scene');
  const unlocked = new Set();
  let index = 0;
  let elapsed = 0;
  let isPaused = false;
  let isClosing = false;

  part('who').textContent = who;
  part('logo').hidden = !logo;
  if (logo) part('logo').src = logo;
  part('share').hidden = !onShare;
  const toggleSound = controlSound(part('sound'), audio);

  // ---- Music ----
  const plan = listeningPlan(route, items.map((item) => item.mood));
  const played = new Set();
  let segment = -1;
  audio.onEnded = () => {
    const next = plan.spare.find((slug) => !played.has(slug) && !plan.tracks.includes(slug));
    if (!next) return null;
    played.add(next);
    plan.tracks[segment] = next;
    return next;
  };
  function playSegment(wanted) {
    segment = wanted;
    const slug = plan.tracks[wanted] ?? null;
    if (slug) played.add(slug);
    audio.play(slug);
    audio.preload(plan.tracks[wanted + 1]);
  }

  // ---- Slides ----
  const dots = items.map(() => document.createElement('li'));
  part('dots').replaceChildren(...dots);
  const bar = document.createElement('i');
  let isStruggling = false;

  function unlock() {
    unlocked.add(items[index].key);
    elapsed = Math.max(elapsed, READ_AFTER_ANSWER);
  }

  function show(wanted) {
    const item = items[wanted];
    if (!item) return;
    index = wanted;
    elapsed = 0;
    // Between two slides only: the one shown would enter again.
    if (isStruggling) lighten();
    for (const former of scene.children) {
      former.classList.add('out');
      former.setAttribute('aria-hidden', 'true');
    }
    const layer = document.createElement('div');
    layer.className = `sc a-${item.accent}`;
    layer.classList.toggle('up', Boolean(item.up));
    layer.classList.toggle('cine', Boolean(item.cine));
    const inner = document.createElement('div');
    inner.className = 'sc-in';
    render(inner, item, unlock);
    layer.append(inner);
    scene.append(layer);
    // Two frames: the browser paints the start before the entrances.
    requestAnimationFrame(() => requestAnimationFrame(() => layer.classList.add('on')));
    setTimeout(() => { for (const former of scene.querySelectorAll('.sc.out')) former.remove(); }, isCalm() ? 0 : LEAVES_IN);

    overlay.style.setProperty('--wr-hi', INKS[item.accent]);
    overlay.classList.toggle('is-cine', Boolean(item.cine));
    stage.classList.toggle('is-cine', Boolean(item.cine));
    part('previous').disabled = wanted === 0;
    dots.forEach((dot, i) => {
      dot.classList.toggle('is-past', i < wanted);
      dot.classList.toggle('is-next', i > wanted);
      dot.classList.toggle('is-now', i === wanted);
      dot.classList.toggle('is-near', Math.abs(i - wanted) <= 1);
    });
    dots[wanted].append(bar);
    part('announce').textContent = told('wr_slide_of', { n: wanted + 1, total: items.length });
    playSegment(plan.segment[wanted] ?? 0);
  }

  function next() {
    const following = nextIndex(index, items.length);
    if (following === null) onFinish();
    else show(following);
  }
  const previous = () => show(prevIndex(index));

  function close() {
    if (isClosing) return;
    isClosing = isPaused = true;
    overlay.classList.add('wr-closing');
    setTimeout(onClose, isCalm() ? 0 : CLOSES_IN);
  }

  // ---- Time ----
  let frame = 0;
  let last = performance.now();
  const measure = frameMeter(() => { isStruggling = true; });
  function tick(now) {
    frame = requestAnimationFrame(tick);
    const passed = now - last;
    last = now;
    measure(passed);
    const item = items[index];
    const duration = slideDuration(item);
    const isHalted = isPaused || isHeld();
    const isLocked = duration === 0 || (item.locked && !unlocked.has(item.key));
    part('paused').hidden = !isHalted;
    if (!isHalted && !isLocked && !document.hidden) elapsed += passed;
    bar.style.width = `${barProgress(index, index, elapsed, duration) * 100}%`;
    if (duration > 0 && elapsed >= duration) next();
  }

  // ---- Gestures ----
  let isHolding = false;
  let holdTimer;
  let start = null;
  let isDragging = false;

  function drag(distance) {
    stage.classList.toggle('is-dragging', isDragging);
    stage.style.transform = distance ? `translateY(${distance}px) scale(${1 - Math.min(distance, 400) / 4000})` : '';
  }
  function endSwipe() {
    start = null;
    if (isDragging) isDragging = isPaused = false;
    drag(0);
  }

  stage.addEventListener('pointerdown', (event) => {
    if (isControl(event.target)) return;
    start = event.pointerType === 'mouse' ? null : { x: event.clientX, y: event.clientY, at: event.timeStamp };
    isHolding = false;
    clearTimeout(holdTimer);
    holdTimer = setTimeout(() => { isHolding = isPaused = true; }, HOLDS_AFTER);
  });
  stage.addEventListener('pointermove', (event) => {
    if (!start) return;
    const down = event.clientY - start.y;
    if (!isDragging) {
      if (down < 12 || down < Math.abs(event.clientX - start.x)) return;
      clearTimeout(holdTimer);
      isHolding = false;
      isDragging = isPaused = true;
    }
    drag(Math.max(0, down));
  });
  stage.addEventListener('pointerup', (event) => {
    if (isDragging) {
      const isClosed = swipeCloses(event.clientY - start.y, event.timeStamp - start.at);
      endSwipe();
      if (isClosed) close();
      return;
    }
    start = null;
    clearTimeout(holdTimer);
    if (isHolding) {
      isHolding = isPaused = false;
      return;
    }
    if (isControl(event.target)) return;
    const box = stage.getBoundingClientRect();
    if (tapDirection(event.clientX, box.left, box.width) === 'prev') previous();
    else next();
  });
  stage.addEventListener('pointercancel', () => {
    endSwipe();
    clearTimeout(holdTimer);
    if (isHolding) isHolding = isPaused = false;
  });
  stage.addEventListener('contextmenu', (event) => event.preventDefault());

  part('share').addEventListener('click', () => onShare?.(index));
  part('close').addEventListener('click', close);
  part('previous').addEventListener('click', previous);
  part('next').addEventListener('click', next);

  function onKey(event) {
    const from = event.target instanceof Element ? event.target : null;
    if (isHeld() || from?.closest('input, textarea, dialog')) return;
    const isOnButton = Boolean(from?.closest('button'));
    if (event.key === 'ArrowRight') next();
    else if (event.key === 'ArrowLeft') previous();
    else if (event.key === ' ' && !isOnButton) isPaused = !isPaused;
    else if (event.key.toLowerCase() === 'm' && !isOnButton) toggleSound();
    else if (event.key === 'Escape') close();
    else return;
    event.preventDefault();
  }
  addEventListener('keydown', onKey);

  holder.append(overlay);
  audio.init();
  stage.focus({ preventScroll: true });
  show(0);
  frame = requestAnimationFrame(tick);

  return {
    /** The recap plays the last track again. */
    finishAudio: () => playSegment(Math.max(0, plan.tracks.length - 1)),
    remove() {
      cancelAnimationFrame(frame);
      clearTimeout(holdTimer);
      removeEventListener('keydown', onKey);
      overlay.remove();
    },
  };
}
