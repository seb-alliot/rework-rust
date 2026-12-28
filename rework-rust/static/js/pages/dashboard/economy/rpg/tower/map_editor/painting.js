// The tools, and what the pointer puts down on the map.
import { cellsOf, copyOf, isEntry, isExit, isWarp, newRoom } from 'kotbo/tower-floors';
import { CELL, FRAME, TOP } from './measures.js';

export function addPainting(tower) {
  function pickTool(type) {
    tower.tool = type;
    tower.sample = null;
    tower.draw();
  }

  function pickSample(room) {
    tower.sample = copyOf(room);
    tower.tool = room.type;
    const families = tower.all('[data-family]').filter((family) => family.querySelector(`[data-tool="${tower.tool}"]`));
    if (families.every(({ hidden }) => hidden)) openFamily(families[0].dataset.family);
    tower.draw();
  }

  function openFamily(id) {
    for (const family of tower.all('[data-family]')) family.hidden = family.dataset.family !== id;
    for (const tab of tower.all('[data-opens-family]')) tab.setAttribute('aria-selected', String(tab.dataset.opensFamily === id));
  }

  // Painting.

  /** The tools that are put down one at a time. */
  const isSingle = (type) => isEntry(type) || isExit(type) || isWarp(type);
  const toolOf = ({ erases }) => (erases ? 'ERASE' : tower.tool);

  /** What the open floor becomes once `type` is put down on a cell; `null`: the same. */
  function painted(x, y, type) {
    const floor = tower.open();
    const there = tower.roomAt(x, y);
    if (type === 'ERASE') return there ? floor.rooms.filter((room) => room !== there) : null;
    const isSame = there?.type === type && there.x === x && there.y === y;
    const copied = tower.sample?.type === type ? tower.sample : null;
    if (isSame && !copied) return null;
    if (type === 'BOSS' && (x + 1 >= floor.width || y + 1 >= floor.height)) return null;
    if (floor.rooms.length >= tower.mostRooms && !there) return null;
    // A key isn't copied: a room painted again keeps its own.
    const room = copied ? { ...copyOf(copied, x, y), key: isSame && there.key } : newRoom(x, y, type);
    const covered = new Set(cellsOf(room).map(([right, down]) => tower.roomAt(right, down)));
    const stays = (other) => !covered.has(other)
      // One kind of entry, one exit, one of each end of a portal.
      && !(isEntry(type) && isEntry(other.type) && (other.type !== type || type === 'START'))
      && !(isExit(type) && isExit(other.type))
      && !(isWarp(type) && other.type === type);
    return [...floor.rooms.filter(stays), room];
  }

  function paint(x, y) {
    const type = toolOf(tower.stroke);
    if (type === 'SELECT') {
      tower.pickedId = tower.roomAt(x, y)?.id ?? null;
      return tower.draw();
    }
    const rooms = painted(x, y, type);
    if (rooms) {
      // One press is undone at once.
      if (!tower.stroke.isKept) tower.remember();
      tower.stroke.isKept = true;
      tower.replace({ ...tower.open(), rooms });
    }
    if (type !== 'ERASE') tower.pickedId = tower.roomAt(x, y)?.id ?? null;
    tower.draw();
  }

  const zoneOf = ({ corner, end }) => ({
    x: Math.min(corner[0], end[0]), y: Math.min(corner[1], end[1]), width: Math.abs(corner[0] - end[0]) + 1, height: Math.abs(corner[1] - end[1]) + 1,
  });

  /** The cell under the pointer, `null` out of the floor. */
  function cellUnder({ clientX, clientY }) {
    const point = new DOMPoint(clientX, clientY).matrixTransform(tower.map.getScreenCTM().inverse());
    const x = Math.floor((point.x - FRAME) / CELL);
    const y = Math.floor((point.y - FRAME - TOP) / CELL);
    return x >= 0 && y >= 0 && x < tower.open().width && y < tower.open().height ? [x, y] : null;
  }

  if (tower.mayEdit) {
    tower.map.addEventListener('contextmenu', (event) => event.preventDefault());
    tower.map.addEventListener('pointerdown', (event) => {
      const cell = cellUnder(event);
      if (!cell || (event.button !== 0 && event.button !== 2)) return;
      if (event.button === 0 && event.altKey) {
        if (tower.roomAt(...cell)) pickSample(tower.roomAt(...cell));
        return;
      }
      tower.map.setPointerCapture(event.pointerId);
      tower.stroke = { erases: event.button === 2, last: cell.join() };
      const type = toolOf(tower.stroke);
      if (event.shiftKey && type !== 'SELECT' && !isSingle(type)) {
        Object.assign(tower.stroke, { corner: cell, end: cell });
        return tower.draw();
      }
      tower.stroke.paints = type !== 'SELECT' && !isSingle(type);
      paint(...cell);
    });
    tower.map.addEventListener('pointermove', (event) => {
      const cell = tower.stroke && cellUnder(event);
      if (!cell || tower.stroke.last === cell.join()) return;
      tower.stroke.last = cell.join();
      if (tower.stroke.corner) {
        tower.stroke.end = cell;
        tower.draw();
      } else if (tower.stroke.paints && tower.roomAt(...cell)?.type !== 'BOSS') paint(...cell);
    });
    tower.map.addEventListener('pointerup', () => {
      if (tower.stroke?.corner) {
        const { x, y, width, height } = zoneOf(tower.stroke);
        tower.stroke.corner = null;
        for (let down = y; down < y + height; down++) for (let right = x; right < x + width; right++) paint(right, down);
      }
      tower.stroke = null;
      tower.draw();
    });
    tower.map.addEventListener('pointercancel', () => {
      tower.stroke = null;
      tower.draw();
    });
  }

  Object.assign(tower, { pickTool, pickSample, openFamily, isSingle, toolOf, zoneOf });
}
