// What the pointer does on the grids of the planning: a block is moved, made
// longer or dropped beside, a task without a day is put on a day, and hours left
// empty are drawn. `planning.js` starts it once; it follows the grids drawn
// again after. A finger scrolls: it only taps.
//   [data-track="down"|"across"][data-day]     a day, along its hours; `data-first`
//                                              and `data-last`: its minutes shown
//   [data-cell][data-day]                      a day of a month, which has none
//   [data-moves], [data-todo], [data-grip]     what moves
import { notices } from 'kotbo/notices';
import { runLater } from 'kotbo/undo';
import { send } from 'kotbo/send';
import { instantIn } from 'kotbo/zoned-time';

const MINUTE = 60_000;
const DAY = 24 * 60;
const THRESHOLD = 4;
/** What a move and a length count in. */
const STEP = 15;
/** What drawing counts in. */
const SLOT = 30;
const TODO_LENGTH = 60;
const REMOVAL_SECONDS = 5;
/** What a person can't do at the same time. */
const EXCLUSIVE = '[data-item^="meeting:"], [data-item^="call:"], [data-item^="absence:"]';

const clamp = (value, least, most) => Math.min(most, Math.max(least, value));
const stepped = (minutes) => Math.round(minutes / STEP) * STEP;

/** `2026-12-21T18:30`, `minutes` after the midnight of `day` or after a time. */
export const writtenAt = (from, minutes) =>
  new Date(Date.parse(`${from.length > 10 ? from : `${from}T00:00`}Z`) + minutes * MINUTE).toISOString().slice(0, 16);
const minutesOf = (written) => Number(written.slice(11, 13)) * 60 + Number(written.slice(14, 16));
const daysBetween = (from, to) => (Date.parse(to) - Date.parse(from)) / (DAY * MINUTE);

const spanOf = ({ dataset }) => ({ first: Number(dataset.first ?? 0), last: Number(dataset.last ?? DAY) });

function minutesAt(track, { clientX, clientY }) {
  const box = track.getBoundingClientRect();
  const { first, last } = spanOf(track);
  const part = track.dataset.track === 'down' ? (clientY - box.top) / box.height : (clientX - box.left) / box.width;
  return first + clamp(part, 0, 1) * (last - first);
}

/** The half hour of `track` under the pointer. */
export function slotAt(track, event) {
  const { first, last } = spanOf(track);
  return clamp(Math.floor(minutesAt(track, event) / SLOT) * SLOT, first, last - SLOT);
}

/** Draws `from` to `until` on `track`. */
export function drawGhost(track, from, until, note = '') {
  const { first, last } = spanOf(track);
  const ghost = track.querySelector('.plan-ghost') ?? track.appendChild(Object.assign(document.createElement('div'), { className: 'plan-ghost' }));
  const part = (minutes) => `${(clamp(minutes, 0, last - first) / (last - first)) * 100}%`;
  ghost.style.setProperty('--at', part(from - first));
  ghost.style.setProperty('--length', part(until - from));
  const said = `${writtenAt('2000-01-01', from).slice(11)} – ${writtenAt('2000-01-01', until).slice(11)}`;
  ghost.replaceChildren(Object.assign(document.createElement('b'), { textContent: said }), ...(note ? [Object.assign(document.createElement('small'), { textContent: note })] : []));
  return ghost;
}

const clearMarks = () => {
  for (const ghost of document.querySelectorAll('.plan-ghost')) ghost.remove();
  for (const cell of document.querySelectorAll('.is-over')) cell.classList.remove('is-over');
};

/** The browser still sends a click once the pointer is up. */
function skipNextClick() {
  const stop = (event) => {
    event.preventDefault();
    event.stopPropagation();
  };
  addEventListener('click', stop, { capture: true, once: true });
  setTimeout(() => removeEventListener('click', stop, { capture: true }));
}

const under = ({ clientX, clientY }, wanted) => document.elementFromPoint(clientX, clientY)?.closest(wanted);
const copiesOf = (key) => document.querySelectorAll(`[data-item="${CSS.escape(key)}"]`);

let gesture;
export const isDragging = () => Boolean(gesture?.hasMoved);

/** `adds(track, from, until)`: hours were drawn. `asks(link)`: what to remove
    with a meeting has to be asked. `written()`: something was written. */
export function followPointer({ zone, texts, adds, asks, written }) {
  function clashesWith(track, key, from, until) {
    const titles = [...track.querySelectorAll(EXCLUSIVE)]
      .filter(({ dataset }) => dataset.item !== key && Number(dataset.from) < until && from < Number(dataset.until))
      .map((block) => block.querySelector('.plan-item__title').textContent.trim());
    return titles.length ? texts.clash.replace('{titles}', () => titles.join(', ')) : '';
  }

  async function write(declared, body, moving) {
    try {
      await send(...declared.split(' ', 2), body);
      written();
    } catch ({ reason }) {
      clearMarks();
      moving?.classList.remove('is-moving');
      notices.error(reason || texts.move);
    }
  }

  const bodyOf = (moves, start, minutes) => {
    const at = (time) => instantIn(zone, time).toISOString();
    return moves.kind === 'task' ? { dueDate: at(start) } : { scheduledAt: at(start), endedAt: at(writtenAt(start, minutes)) };
  };

  /* Each kind of gesture: `show` follows the pointer, `drop` does it. */
  function drawing(track, event) {
    const begun = slotAt(track, event);
    let range;
    return {
      show(now) {
        const at = slotAt(track, now);
        range = [Math.min(begun, at), Math.max(begun, at) + SLOT];
        drawGhost(track, ...range);
      },
      drop: () => adds(track, ...range),
      keepsMarks: true,
    };
  }

  function lengthening(block, track, event) {
    const moves = JSON.parse(block.dataset.moves);
    const [from, until] = [Number(block.dataset.from), Number(block.dataset.until)];
    const begun = minutesAt(track, event);
    const { last } = spanOf(track);
    let end = until;
    return {
      moving: block,
      show(now) {
        end = clamp(until + stepped(minutesAt(track, now) - begun), Math.min(from + STEP, last), last);
        drawGhost(track, from, end, clashesWith(track, block.dataset.item, from, end));
      },
      drop() {
        if (end === until) return false;
        return write(moves.writes, bodyOf(moves, moves.start, moves.minutes + end - until), block);
      },
    };
  }

  function removed(block, moves) {
    if (moves.removal === 'ask') {
      asks(block.href);
      return false;
    }
    const copies = [...copiesOf(block.dataset.item)];
    runLater({
      text: moves.removed,
      seconds: REMOVAL_SECONDS,
      apply: () => { for (const copy of copies) copy.hidden = true; },
      async commit() {
        try {
          if (moves.removal === 'back') await send(...moves.writes.split(' ', 2), { dueDate: null });
          else await send('DELETE', moves.writes.split(' ')[1]);
        } catch (error) {
          notices.error(error.reason || document.body.dataset.saveFailed);
          throw error;
        }
        written();
      },
      revert: () => { for (const copy of copies) copy.hidden = false; },
    });
    return false;
  }

  function moving(block, event) {
    const moves = JSON.parse(block.dataset.moves);
    const home = block.closest('[data-track]');
    const homeDay = block.closest('[data-day]')?.dataset.day ?? moves.start.slice(0, 10);
    const hasSpan = home && block.dataset.from !== undefined;
    const from = hasSpan ? Number(block.dataset.from) : minutesOf(moves.start);
    const length = hasSpan ? Number(block.dataset.until) - from : Math.min(moves.minutes, DAY);
    const grabbed = hasSpan ? minutesAt(home, event) - from : 0;
    const zoneBeside = document.querySelector('[data-plan-drop]');
    let place;

    /** Where it would go: a track, its first minute there, and its new start. */
    function placeAt(now) {
      const beside = under(now, '#plan-side');
      if (beside) return { beside };
      const cell = under(now, '[data-cell]');
      if (cell) return { cell, start: writtenAt(moves.start, daysBetween(homeDay, cell.dataset.day) * DAY) };
      let track = under(now, '[data-track]');
      if (!track) return undefined;
      // Only a task goes from one person to another.
      if (home && track.dataset.person !== undefined && moves.kind !== 'task') track = home;
      const { first, last } = spanOf(track);
      const wanted = from + stepped(minutesAt(track, now) - grabbed - from);
      const at = length > last - first ? wanted : clamp(wanted, first, last - length);
      return { track, at, start: writtenAt(moves.start, daysBetween(homeDay, track.dataset.day) * DAY + at - from) };
    }

    return {
      moving: block,
      begin() {
        zoneBeside.textContent = moves.removal === 'back' ? texts.back : texts.delete;
        zoneBeside.hidden = false;
      },
      show(now) {
        place = placeAt(now);
        clearMarks();
        zoneBeside.classList.toggle('is-over', Boolean(place?.beside));
        if (place?.beside) zoneBeside.dataset.says = texts.drop;
        else delete zoneBeside.dataset.says;
        if (place?.track) drawGhost(place.track, place.at, place.at + length, clashesWith(place.track, block.dataset.item, place.at, place.at + length));
        place?.cell?.classList.add('is-over');
      },
      drop() {
        if (place?.beside) return removed(block, moves);
        if (!place) return false;
        const person = place.track?.dataset.person;
        const changesHands = moves.kind === 'task' && person !== undefined && person !== home?.dataset.person;
        if (place.start === moves.start && !changesHands) return false;
        if (moves.kind === 'meeting' && instantIn(zone, place.start) < new Date()) {
          notices.error(texts.past);
          return false;
        }
        return write(moves.writes, { ...bodyOf(moves, place.start, moves.minutes), ...(changesHands ? { assigneeId: person } : {}) }, block);
      },
      end() {
        zoneBeside.hidden = true;
        zoneBeside.classList.remove('is-over');
        delete zoneBeside.dataset.says;
      },
    };
  }

  function placing(todo) {
    let place;
    return {
      moving: todo,
      show(now) {
        clearMarks();
        const track = under(now, '[data-track]');
        if (!track) {
          place = undefined;
          return;
        }
        const { first, last } = spanOf(track);
        const at = clamp(stepped(minutesAt(track, now)), first, last - TODO_LENGTH);
        place = { track, at };
        drawGhost(track, at, at + TODO_LENGTH, clashesWith(track, '', at, at + TODO_LENGTH));
      },
      drop: () => (place ? placeTodo(todo.dataset.todo, place.track, place.at, todo) : false),
    };
  }

  /** Puts a task without a day at `minutes` of `track`. */
  function placeTodo(writes, track, minutes, todo) {
    const { day, person } = track.dataset;
    return write(writes, { dueDate: instantIn(zone, writtenAt(day, minutes)).toISOString(), ...(person ? { assigneeId: person } : {}) }, todo);
  }

  function gestureFrom(event) {
    const { target } = event;
    const track = target.closest('[data-track]');
    const block = target.closest('[data-moves]');
    if (block) return track && target.closest('[data-grip]') ? lengthening(block, track, event) : moving(block, event);
    const todo = target.closest('[data-todo]');
    if (todo) return placing(todo);
    return track && !target.closest('a') ? drawing(track, event) : undefined;
  }

  document.addEventListener('pointerdown', (event) => {
    if (gesture || event.button !== 0 || event.pointerType === 'touch' || !event.target.closest('.plan')) return;
    // That click closes what is open.
    if (document.querySelector(':popover-open:not(.undo)')) return;
    const started = gestureFrom(event);
    if (!started) return;
    gesture = { ...started, pointer: event.pointerId, x: event.clientX, y: event.clientY, hasMoved: false };
  });

  let last;
  document.addEventListener('pointermove', (event) => {
    if (event.pointerId !== gesture?.pointer) return;
    if (!gesture.hasMoved) {
      if (Math.hypot(event.clientX - gesture.x, event.clientY - gesture.y) < THRESHOLD) return;
      gesture.hasMoved = true;
      gesture.begin?.();
      gesture.moving?.classList.add('is-moving');
      document.documentElement.classList.add('is-dragging');
    }
    last = event;
    gesture.show(event);
  });
  // The grid scrolls under a pointer that stays.
  document.addEventListener('scroll', () => { if (isDragging()) gesture.show(last); }, { capture: true, passive: true });

  function finish(isDropped) {
    const done = gesture;
    gesture = undefined;
    if (!done?.hasMoved) return;
    document.documentElement.classList.remove('is-dragging');
    done.end?.();
    const isWritten = isDropped && done.drop();
    if (isWritten || (isDropped && done.keepsMarks)) return;
    done.moving?.classList.remove('is-moving');
    clearMarks();
  }
  document.addEventListener('pointerup', (event) => {
    if (event.pointerId !== gesture?.pointer) return;
    if (gesture.hasMoved) skipNextClick();
    finish(true);
  });
  document.addEventListener('pointercancel', ({ pointerId }) => { if (pointerId === gesture?.pointer) finish(false); });
  addEventListener('keydown', (event) => {
    if (event.key !== 'Escape' || !gesture) return;
    event.preventDefault();
    event.stopPropagation();
    if (gesture.hasMoved) addEventListener('pointerup', skipNextClick, { capture: true, once: true });
    finish(false);
  }, { capture: true });
  // Links would be dragged by the browser.
  document.addEventListener('dragstart', (event) => {
    if (event.target.closest?.('[data-item], [data-todo]')) event.preventDefault();
  });

  return { placeTodo };
}
