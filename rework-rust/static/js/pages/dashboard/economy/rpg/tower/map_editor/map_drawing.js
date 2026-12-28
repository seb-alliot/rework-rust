// The open floor and the list of the floors, drawn as pictures.
import { labeled } from 'kotbo/labeled';
import { corridors, distances, isEntry, isFought, occupied, patrolled } from 'kotbo/tower-floors';
import { CELL, FRAME, TOP } from './measures.js';

// Beyond, the floors are listed without their picture.
const MOST_PICTURED = 30;

export function addMapDrawing(tower) {
  // What is shown.

  const SVG = 'http://www.w3.org/2000/svg';
  function drawing(name, attributes = {}, ...children) {
    const element = document.createElementNS(SVG, name);
    for (const [key, value] of Object.entries(attributes)) if (value !== undefined) element.setAttribute(key, value);
    element.append(...children);
    return element;
  }

  const boxOf = ({ x, y, type }, inset) => {
    const side = (type === 'BOSS' ? 2 : 1) * CELL - 2 * inset;
    return { x: x * CELL + inset, y: y * CELL + inset, width: side, height: side, rx: type === 'BOSS' ? 18 : 10 };
  };
  const middleOf = ({ x, y, type }) => {
    const half = type === 'BOSS' ? 1 : 0.5;
    return [(x + half) * CELL, (y + half) * CELL];
  };
  const factorOf = (percent) => `×${percent / 100}`;
  const titleOf = ({ number, letter }) => (letter
    ? tower.say('eco_tower_floor_variant_label', { floor: number, variant: letter })
    : tower.say('eco_tower_floor_label', { floor: number }));

  function iconOf(type, size, x = 0, y = 0) {
    const icon = tower.find(`[data-tool="${type}"] .icon`).cloneNode(true);
    for (const [name, value] of Object.entries({ width: size, height: size, x, y })) icon.setAttribute(name, value);
    return icon;
  }

  function drawnRoom(room, { far, entrances, zone, dead, worst }) {
    const { type, id, powerPercent } = room;
    const isBoss = type === 'BOSS';
    const isNear = far.has(id);
    const [middle, center] = middleOf(room);
    const size = isBoss ? 40 : 22;
    const [left, top] = [room.x * CELL, room.y * CELL];
    const [right, bottom] = [left + (isBoss ? 2 : 1) * CELL, top + (isBoss ? 2 : 1) * CELL];
    const note = (className, x, y, text) => drawing('text', { class: `tower-map__note ${className}`, x, y }, text);
    const about = [room.foe ? labeled(tower.labelOf(type), room.foe) : tower.labelOf(type), tower.hintOf(type)];
    if (isFought(type) && powerPercent !== 100) {
      about.push(tower.say(room.powerReward ? 'eco_tower_map_power_value_reward' : 'eco_tower_map_power_value', { percent: powerPercent }));
    }
    if (!isNear) about.push(tower.say('eco_tower_map_unreachable_tip'));
    else if (!isEntry(type)) about.push(tower.say('eco_tower_map_distance_tip', { rooms: far.get(id) }));
    const group = drawing('g', { class: 'tower-map__room', 'data-type': type },
      drawing('title', {}, about.join('\n')),
      drawing('rect', { ...boxOf(room, 5), class: 'tower-map__box', 'data-lost': isNear ? undefined : '', 'data-picked': id === tower.pickedId ? '' : undefined }),
      iconOf(type, size, middle - size / 2, center - size / 2 - (isBoss ? 6 : 0)));
    if (isBoss) group.append(note('tower-map__note--middle', middle, bottom - 16, room.foe ?? 'BOSS'));
    if (isNear && !isEntry(type)) group.append(note('tower-map__note--far', left + 11, top + 17, far.get(id)));
    const mark = { ENTRANCE: entrances.indexOf(room) + 1, WELL: '?', WARP_A: 'A', WARP_B: 'B' }[type];
    if (mark) group.append(note('tower-map__note--middle tower-map__note--mark', right - 12, bottom - 10, mark));
    if (room.key) {
      const key = iconOf('PRISONER', 14, right - 22, bottom - 22);
      key.classList.add('tower-map__key');
      group.append(key);
    }
    if (zone.has(id)) group.append(drawing('rect', { ...boxOf(room, 3), class: 'tower-map__zone' }));
    if (dead[id]) {
      group.append(
        drawing('rect', { ...boxOf(room, 5), class: 'tower-map__deaths', 'fill-opacity': 0.15 + 0.55 * (dead[id] / worst) }),
        note('tower-map__note--middle tower-map__note--deaths', middle, bottom - 10, tower.say('eco_tower_death_count', { count: dead[id] })));
    }
    if (isFought(type) && powerPercent !== 100) {
      group.append(note(`tower-map__note--end tower-map__note--${powerPercent > 100 ? 'harder' : 'easier'}`, right - 10, top + 17, factorOf(powerPercent)));
    }
    return group;
  }

  /** The tower in stone, and the floor in its frame. */
  function drawMap(deathsHere) {
    const floor = tower.open();
    const cells = occupied(floor);
    const [wide, high] = [floor.width * CELL + FRAME * 2, floor.height * CELL + FRAME * 2];
    tower.map.setAttribute('viewBox', `0 0 ${wide} ${high + TOP}`);
    // An odd number: one on each corner.
    const battlements = Math.max(5, Math.round(wide / 44) | 1);
    const width = wide / battlements;
    const stones = Array.from({ length: Math.ceil(battlements / 2) }, (_, index) => drawing('rect', { x: width * index * 2, y: 0, width, height: TOP + 2, fill: 'url(#tower-bricks)' }));
    stones.push(
      drawing('rect', { x: 0, y: TOP, width: wide, height: high, rx: 6, fill: 'url(#tower-bricks)' }),
      drawing('rect', { class: 'tower-map__ground', x: FRAME - 4, y: TOP + FRAME - 4, width: floor.width * CELL + 8, height: floor.height * CELL + 8, rx: 6 }));
    const inside = drawing('g', { transform: `translate(${FRAME} ${FRAME + TOP})` });
    for (let y = 0; y < floor.height; y++) {
      for (let x = 0; x < floor.width; x++) inside.append(drawing('rect', { class: 'tower-map__cell', x: x * CELL + 2, y: y * CELL + 2, width: CELL - 4, height: CELL - 4, rx: 8 }));
    }
    const line = (className, from, to) => {
      const [[x1, y1], [x2, y2]] = [middleOf(from), middleOf(to)];
      return drawing('line', { class: className, x1, y1, x2, y2 });
    };
    inside.append(...corridors(floor).map(([from, to]) => line('tower-map__corridor', from, to)));
    const ends = ['WARP_A', 'WARP_B'].map((type) => floor.rooms.find((room) => room.type === type));
    if (ends[0] && ends[1]) inside.append(line('tower-map__portal', ...ends));
    const dead = tower.showsDeaths ? deathsHere : {};
    const around = {
      far: distances(floor),
      entrances: floor.rooms.filter(({ type }) => type === 'ENTRANCE'),
      zone: tower.picked()?.type === 'WANDERER' ? patrolled(tower.picked(), cells) : new Set(),
      dead,
      worst: Math.max(1, ...Object.values(dead)),
    };
    inside.append(...floor.rooms.map((room) => drawnRoom(room, around)));
    if (tower.stroke?.corner) {
      const { x, y, width: across, height } = tower.zoneOf(tower.stroke);
      const type = tower.toolOf(tower.stroke);
      inside.append(drawing('rect', { class: 'tower-map__fill', 'data-type': type, x: x * CELL + 2, y: y * CELL + 2, width: across * CELL - 4, height: height * CELL - 4, rx: 8 }));
    }
    tower.map.replaceChildren(tower.map.querySelector('defs'), ...stones, inside);
  }

  function drawList(tags) {
    const isLong = tower.floors.length > MOST_PICTURED;
    const rows = tower.floors.map((floor, index) => {
      const row = tower.find('[data-floor-row]').content.firstElementChild.cloneNode(true);
      const { letter, chance } = tags[index];
      const part = (name) => row.querySelector(`[data-part="${name}"]`);
      row.dataset.at = index;
      if (index === tower.at) row.setAttribute('aria-current', 'true');
      part('title').textContent = titleOf(tags[index]) + (letter ? ` · ${chance} %` : '');
      part('name').textContent = floor.name || '–';
      part('rooms').textContent = tower.say('eco_tower_map_summary', { rooms: floor.rooms.length, max: tower.mostRooms });
      part('wrong').toggleAttribute('hidden', !tower.isWrong(floor));
      if (tower.isWrong(floor)) row.title = tower.say('eco_tower_floor_invalid');
      if (isLong) part('picture').remove();
      else {
        part('picture').setAttribute('viewBox', `0 0 ${floor.width} ${floor.height}`);
        part('picture').append(...floor.rooms.map(({ x, y, type }) => {
          const side = (type === 'BOSS' ? 2 : 1) - 0.2;
          return drawing('rect', { 'data-type': type, x: x + 0.1, y: y + 0.1, width: side, height: side, rx: 0.2 });
        }));
      }
      return row;
    });
    // As a tower is read: from its top.
    tower.list.classList.toggle('tower-floors__list--long', isLong);
    tower.list.replaceChildren(...rows.reverse());
  }

  Object.assign(tower, { factorOf, titleOf, iconOf, drawMap, drawList });
}
