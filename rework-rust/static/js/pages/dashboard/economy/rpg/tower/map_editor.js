// The editor of the floors: `components/rpg/tower/map_editor.html`. A floor is
// replaced at each change, never written in: that is what undoing gives back.
//   data-does="undo"     what a button does, `DOES` below
//   data-tool="BOSS"     what the pointer puts down
//   data-floor="name"    a setting of the open floor
//   data-room="foe"      a setting of the picked room; `data-for`: the rooms it is for
//   data-shows="depth"   a line written here
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import {
  OFFERS, cellsOf, cloneOf, copyOf, corridors, depthOfExit, distances, example, holdsFoe, isEntry, isExit, isFought,
  isWarp, keyOf, levels, newFloor, newRoom, numbered, occupied, patrolled, read, turned, within, wrongs,
} from 'kotbo/tower-floors';

const CELL = 56;
// The stone around the floor, and the height of its battlements.
const FRAME = 18;
const TOP = 22;
const MOST_UNDONE = 50;
const MOST_TRAITS = 2;
// Beyond, the floors are listed without their picture.
const MOST_PICTURED = 30;
// The strength of a usual monster; it grows half as fast after this level.
const HEALTH = 70;
const STEEP_LEVELS = 24;

/** Brings `editor` to life, until `signal` says it is gone. */
function edit(editor, signal) {
  const { floors: saved, foes, deaths, growth, loops, mayEdit, size, mostRooms, mostFloors, texts } = JSON.parse(editor.querySelector('[data-editor-data]').textContent);
  const find = (selector) => editor.querySelector(selector);
  const all = (selector) => [...editor.querySelectorAll(selector)];
  const map = find('[data-map]');
  const list = find('[data-floors]');

  const written = (value) => value.toLocaleString(document.documentElement.lang);
  const say = (name, values = {}) => texts[name].replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole);
  const limits = { size, mostRooms, modifiers: valuesOf('modifier'), themes: valuesOf('theme') };

  let floors = saved.length ? saved.map(cloneOf) : [newFloor()];
  let at = 0;
  let tool = 'MONSTER';
  /** A room whose settings are painted with its kind. */
  let sample = null;
  let pickedId = null;
  let past = [];
  let future = [];
  let isEdited = false;
  let showsDeaths = false;
  /** The press of the pointer: `erases`, `paints`, its `corner` and `end` when it fills a zone. */
  let stroke = null;
  let isFollowed = true;

  const open = () => floors[at];
  const picked = () => open().rooms.find(({ id }) => id === pickedId);
  const roomAt = (x, y) => occupied(open()).get(`${x},${y}`);
  const isEmpty = () => floors.length === 1 && open().rooms.length === 0;
  const isWrong = (floor) => !isEmpty() && wrongs(floor, mostRooms).length > 0;
  const labelOf = (type) => find(`[data-tool="${type}"] b`).textContent;
  const hintOf = (type) => find(`[data-tool="${type}"]`).title;

  function valuesOf(setting) {
    return [...find(`[data-floor="${setting}"]`).options].map(({ value }) => value);
  }

  // What changes.

  function remember() {
    past = [...past.slice(1 - MOST_UNDONE), open()];
    future = [];
  }

  function replace(floor) {
    floors = floors.with(at, floor);
    isEdited = true;
    if (!picked()) pickedId = null;
    draw();
  }

  /** The open floor with `changes`, that can be undone. */
  function change(changes) {
    remember();
    replace({ ...open(), ...changes });
  }

  function changeRoom(changes) {
    change({ rooms: open().rooms.map((room) => (room.id === pickedId ? { ...room, ...changes } : room)) });
  }

  function undo(from, to) {
    const floor = from.pop();
    if (!floor) return;
    to.push(open());
    replace(floor);
  }

  /** The floors `next`, the one at `index` open. */
  function show(next, index, hasChanged = true) {
    if (!hasChanged && index === at) return;
    // The first one opens the tower: it is a variant of nothing.
    floors = next[0].variant ? next.with(0, { ...next[0], variant: false }) : next;
    if (hasChanged) isEdited = true;
    at = within(index, { min: 0, max: floors.length - 1 });
    [past, future, pickedId] = [[], [], null];
    isFollowed = true;
    draw();
  }

  /** The open floor stays in sight: only the list scrolls, not the page. */
  function follow() {
    const row = list.querySelector('[aria-current]');
    const top = row.offsetTop - list.offsetTop;
    if (top < list.scrollTop) list.scrollTop = top;
    else if (top + row.offsetHeight > list.scrollTop + list.clientHeight) list.scrollTop = top + row.offsetHeight - list.clientHeight;
    isFollowed = false;
  }

  function pickTool(type) {
    tool = type;
    sample = null;
    draw();
  }

  function pickSample(room) {
    sample = copyOf(room);
    tool = room.type;
    const families = all('[data-family]').filter((family) => family.querySelector(`[data-tool="${tool}"]`));
    if (families.every(({ hidden }) => hidden)) openFamily(families[0].dataset.family);
    draw();
  }

  function openFamily(id) {
    for (const family of all('[data-family]')) family.hidden = family.dataset.family !== id;
    for (const tab of all('[data-opens-family]')) tab.setAttribute('aria-selected', String(tab.dataset.opensFamily === id));
  }

  // Painting.

  /** The tools that are put down one at a time. */
  const isSingle = (type) => isEntry(type) || isExit(type) || isWarp(type);
  const toolOf = ({ erases }) => (erases ? 'ERASE' : tool);

  /** What the open floor becomes once `type` is put down on a cell; `null`: the same. */
  function painted(x, y, type) {
    const floor = open();
    const there = roomAt(x, y);
    if (type === 'ERASE') return there ? floor.rooms.filter((room) => room !== there) : null;
    const isSame = there?.type === type && there.x === x && there.y === y;
    const copied = sample?.type === type ? sample : null;
    if (isSame && !copied) return null;
    if (type === 'BOSS' && (x + 1 >= floor.width || y + 1 >= floor.height)) return null;
    if (floor.rooms.length >= mostRooms && !there) return null;
    // A key isn't copied: a room painted again keeps its own.
    const room = copied ? { ...copyOf(copied, x, y), key: isSame && there.key } : newRoom(x, y, type);
    const covered = new Set(cellsOf(room).map(([right, down]) => roomAt(right, down)));
    const stays = (other) => !covered.has(other)
      // One kind of entry, one exit, one of each end of a portal.
      && !(isEntry(type) && isEntry(other.type) && (other.type !== type || type === 'START'))
      && !(isExit(type) && isExit(other.type))
      && !(isWarp(type) && other.type === type);
    return [...floor.rooms.filter(stays), room];
  }

  function paint(x, y) {
    const type = toolOf(stroke);
    if (type === 'SELECT') {
      pickedId = roomAt(x, y)?.id ?? null;
      return draw();
    }
    const rooms = painted(x, y, type);
    if (rooms) {
      // One press is undone at once.
      if (!stroke.isKept) remember();
      stroke.isKept = true;
      replace({ ...open(), rooms });
    }
    if (type !== 'ERASE') pickedId = roomAt(x, y)?.id ?? null;
    draw();
  }

  const zoneOf = ({ corner, end }) => ({
    x: Math.min(corner[0], end[0]), y: Math.min(corner[1], end[1]), width: Math.abs(corner[0] - end[0]) + 1, height: Math.abs(corner[1] - end[1]) + 1,
  });

  /** The cell under the pointer, `null` out of the floor. */
  function cellUnder({ clientX, clientY }) {
    const point = new DOMPoint(clientX, clientY).matrixTransform(map.getScreenCTM().inverse());
    const x = Math.floor((point.x - FRAME) / CELL);
    const y = Math.floor((point.y - FRAME - TOP) / CELL);
    return x >= 0 && y >= 0 && x < open().width && y < open().height ? [x, y] : null;
  }

  if (mayEdit) {
    map.addEventListener('contextmenu', (event) => event.preventDefault());
    map.addEventListener('pointerdown', (event) => {
      const cell = cellUnder(event);
      if (!cell || (event.button !== 0 && event.button !== 2)) return;
      if (event.button === 0 && event.altKey) {
        if (roomAt(...cell)) pickSample(roomAt(...cell));
        return;
      }
      map.setPointerCapture(event.pointerId);
      stroke = { erases: event.button === 2, last: cell.join() };
      const type = toolOf(stroke);
      if (event.shiftKey && type !== 'SELECT' && !isSingle(type)) {
        Object.assign(stroke, { corner: cell, end: cell });
        return draw();
      }
      stroke.paints = type !== 'SELECT' && !isSingle(type);
      paint(...cell);
    });
    map.addEventListener('pointermove', (event) => {
      const cell = stroke && cellUnder(event);
      if (!cell || stroke.last === cell.join()) return;
      stroke.last = cell.join();
      if (stroke.corner) {
        stroke.end = cell;
        draw();
      } else if (stroke.paints && roomAt(...cell)?.type !== 'BOSS') paint(...cell);
    });
    map.addEventListener('pointerup', () => {
      if (stroke?.corner) {
        const { x, y, width, height } = zoneOf(stroke);
        stroke.corner = null;
        for (let down = y; down < y + height; down++) for (let right = x; right < x + width; right++) paint(right, down);
      }
      stroke = null;
      draw();
    });
    map.addEventListener('pointercancel', () => {
      stroke = null;
      draw();
    });
  }

  // The files.

  function download(name, content) {
    const address = URL.createObjectURL(new Blob([content], { type: 'application/json' }));
    Object.assign(document.createElement('a'), { href: address, download: name }).click();
    URL.revokeObjectURL(address);
  }

  function complain(place, message = '') {
    const line = find(`[data-shows="${place}"]`);
    line.textContent = message;
    line.hidden = !message;
  }

  async function importFloor(file) {
    complain('floor-file');
    try {
      const raw = JSON.parse(await file.text());
      const floor = read(raw, limits);
      const { name, variant, weight } = open();
      change({ ...floor, name: typeof raw.name === 'string' ? floor.name : name, variant, weight });
    } catch {
      complain('floor-file', say('eco_tower_map_import_invalid'));
    }
  }

  async function importTower(file) {
    complain('tower-file');
    const unreadable = say('eco_tower_import_all_invalid', { max: mostFloors });
    let raw;
    try {
      raw = JSON.parse(await file.text());
    } catch {
      return complain('tower-file', unreadable);
    }
    const cards = Array.isArray(raw) ? raw : raw?.floors;
    if (!Array.isArray(cards) || !cards.length || cards.length > mostFloors) return complain('tower-file', unreadable);
    const next = [];
    for (const card of cards) {
      try {
        next.push(read(card, limits));
      } catch {
        return complain('tower-file', say('eco_tower_import_all_invalid_card', { card: next.length + 1 }));
      }
    }
    const question = [say('eco_tower_import_all_confirm', { cards: next.length }), say('eco_tower_import_all_confirm_desc', { current: floors.length })];
    if (await asks(question.join('\n'), { confirmLabel: say('eco_tower_import_all_confirm_button'), tone: 'danger' })) show(next, 0);
  }

  // The buttons.

  const clear = () => change({ rooms: [] });
  const turn = (how) => () => open().rooms.length && change(turned(open(), how));

  function move(by) {
    const next = [...floors];
    [next[at], next[at + by]] = [next[at + by], next[at]];
    show(next, at + by);
  }

  async function removeFloor() {
    if (floors.length === 1) return clear();
    const question = [say('eco_tower_floor_delete_confirm', { floor: titleOf(numbered(floors)[at]) }), say('eco_tower_floor_delete_confirm_desc')];
    if (await asks(question.join('\n'), { tone: 'danger' })) show(floors.toSpliced(at, 1), at);
  }

  function jump() {
    const number = find('[data-jumps]').valueAsNumber;
    if (!Number.isInteger(number) || number < 1) return;
    const index = numbered(floors).findIndex((tag) => tag.number === number);
    show(floors, index < 0 ? floors.length - 1 : index, false);
  }

  async function whileBusy(button, work) {
    button.dataset.busy = '';
    draw();
    try {
      await work();
    } catch ({ reason }) {
      notices.error(typeof reason === 'string' ? reason : document.body.dataset.saveFailed);
    }
    delete button.dataset.busy;
    draw();
  }

  const DOES = {
    undo: () => undo(past, future),
    redo: () => undo(future, past),
    example: () => change(example()),
    clear,
    'flip-x': turn('flip-x'),
    'flip-y': turn('flip-y'),
    rotate: turn('rotate'),
    export: () => download(`tour-etage-${at + 1}.json`, JSON.stringify(open(), null, 2)),
    deaths: () => {
      showsDeaths = !showsDeaths;
      draw();
    },
    preview: (button) => whileBusy(button, async () => {
      const { image } = await send(...editor.dataset.previews.split(' '), { layout: open(), floor: numbered(floors)[at].number });
      find('[data-preview-image]').src = image;
      document.getElementById('floor-preview').showModal();
    }),
    'drop-sample': () => pickTool(tool),
    'pick-sample': () => pickSample(picked()),
    add: () => show([...floors, newFloor({ width: open().width, height: open().height })], floors.length),
    duplicate: () => show(floors.toSpliced(at + 1, 0, cloneOf(open())), at + 1),
    up: () => move(1),
    down: () => move(-1),
    remove: removeFloor,
    'export-all': () => download('tour.json', JSON.stringify({ floors })),
    jump,
    'next-wrong': () => {
      const order = floors.map((_, index) => (at + 1 + index) % floors.length);
      show(floors, order.find((index) => isWrong(floors[index])) ?? at, false);
    },
    save: (button) => whileBusy(button, async () => {
      // Nothing drawn: the tower makes its own floors.
      await send(...editor.dataset.writes.split(' '), { floors: isEmpty() ? [] : floors });
      isEdited = false;
      notices.success(editor.dataset.saved);
      await window.htmx.ajax('GET', location.pathname + location.search, { source: '#rpg', target: '#rpg', swap: 'outerHTML show:none' });
    }),
  };

  editor.addEventListener('click', ({ target }) => {
    const button = target.closest('button');
    if (!button) return;
    const { does, tool: type, opensFamily, at: index } = button.dataset;
    if (does) DOES[does](button);
    else if (type) pickTool(type);
    else if (opensFamily) openFamily(opensFamily);
    else if (index) show(floors, Number(index), false);
  });

  const numberIn = (field) => within(Math.trunc(field.valueAsNumber) || Number(field.dataset.usual), { min: Number(field.min), max: Number(field.max) });

  function changeFloor(field) {
    const { floor: setting } = field.dataset;
    const value = field.type === 'checkbox' ? field.checked : field.type === 'number' ? numberIn(field) : field.value;
    if (setting !== 'width' && setting !== 'height') return change({ [setting]: value });
    const { width, height } = { ...open(), [setting]: value };
    // What no longer fits is gone.
    change({ width, height, rooms: open().rooms.filter((room) => cellsOf(room).every(([x, y]) => x < width && y < height)) });
  }

  function changeSetting(field) {
    const { room: setting } = field.dataset;
    const room = picked();
    if (!room) return;
    if (setting === 'traits' || setting === 'offers') {
      const values = all(`[data-room="${setting}"]:checked`).map(({ value }) => value);
      return changeRoom({ [setting]: setting === 'offers' ? OFFERS.filter((offer) => values.includes(offer)) : values });
    }
    if (field.type === 'checkbox') return changeRoom({ [setting]: field.checked });
    if (field.type === 'number') return changeRoom({ [setting]: numberIn(field) });
    changeRoom({ [setting]: 'number' in field.dataset ? Number(field.value) : field.value || null });
  }

  editor.addEventListener('change', ({ target }) => {
    if (target.type === 'file') {
      const [file] = target.files;
      const take = target.dataset.reads === 'tower' ? importTower : importFloor;
      if (file) take(file);
      // The same file can be picked again once it is put right.
      target.value = '';
    } else if (target.dataset.floor) changeFloor(target);
    else if (target.dataset.room) changeSetting(target);
  });

  document.addEventListener('keydown', (event) => {
    if (event.target.matches('[data-jumps]') && event.key === 'Enter') return jump();
    if (event.target.closest('input:not([type="radio"], [type="checkbox"]), textarea, select, dialog')) return;
    if (!mayEdit) return;
    const key = event.key.toLowerCase();
    const isOurs = event.ctrlKey || event.metaKey;
    if (isOurs && key === 'z') (event.shiftKey ? DOES.redo : DOES.undo)();
    else if (isOurs && key === 'y') DOES.redo();
    else if (event.key === 'Delete' && picked()) change({ rooms: open().rooms.filter(({ id }) => id !== pickedId) });
    else if (event.key === 'Escape') {
      pickedId = null;
      stroke = null;
      draw();
      return;
    } else return;
    event.preventDefault();
  }, { signal });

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
    ? say('eco_tower_floor_variant_label', { floor: number, variant: letter })
    : say('eco_tower_floor_label', { floor: number }));

  function iconOf(type, size, x = 0, y = 0) {
    const icon = find(`[data-tool="${type}"] .icon`).cloneNode(true);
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
    const about = [`${labelOf(type)}${room.foe ? ` : ${room.foe}` : ''}`, hintOf(type)];
    if (isFought(type) && powerPercent !== 100) {
      about.push(say(room.powerReward ? 'eco_tower_map_power_value_reward' : 'eco_tower_map_power_value', { percent: powerPercent }));
    }
    if (!isNear) about.push(say('eco_tower_map_unreachable_tip'));
    else if (!isEntry(type)) about.push(say('eco_tower_map_distance_tip', { rooms: far.get(id) }));
    const group = drawing('g', { class: 'tower-map__room', 'data-type': type },
      drawing('title', {}, about.join('\n')),
      drawing('rect', { ...boxOf(room, 5), class: 'tower-map__box', 'data-lost': isNear ? undefined : '', 'data-picked': id === pickedId ? '' : undefined }),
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
        note('tower-map__note--middle tower-map__note--deaths', middle, bottom - 10, say('eco_tower_death_count', { count: dead[id] })));
    }
    if (isFought(type) && powerPercent !== 100) {
      group.append(note(`tower-map__note--end tower-map__note--${powerPercent > 100 ? 'harder' : 'easier'}`, right - 10, top + 17, factorOf(powerPercent)));
    }
    return group;
  }

  /** The tower in stone, and the floor in its frame. */
  function drawMap(deathsHere) {
    const floor = open();
    const cells = occupied(floor);
    const [wide, high] = [floor.width * CELL + FRAME * 2, floor.height * CELL + FRAME * 2];
    map.setAttribute('viewBox', `0 0 ${wide} ${high + TOP}`);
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
    const dead = showsDeaths ? deathsHere : {};
    const around = {
      far: distances(floor),
      entrances: floor.rooms.filter(({ type }) => type === 'ENTRANCE'),
      zone: picked()?.type === 'WANDERER' ? patrolled(picked(), cells) : new Set(),
      dead,
      worst: Math.max(1, ...Object.values(dead)),
    };
    inside.append(...floor.rooms.map((room) => drawnRoom(room, around)));
    if (stroke?.corner) {
      const { x, y, width: across, height } = zoneOf(stroke);
      const type = toolOf(stroke);
      inside.append(drawing('rect', { class: 'tower-map__fill', 'data-type': type, x: x * CELL + 2, y: y * CELL + 2, width: across * CELL - 4, height: height * CELL - 4, rx: 8 }));
    }
    map.replaceChildren(map.querySelector('defs'), ...stones, inside);
  }

  function drawList(tags) {
    const isLong = floors.length > MOST_PICTURED;
    const rows = floors.map((floor, index) => {
      const row = find('[data-floor-row]').content.firstElementChild.cloneNode(true);
      const { letter, chance } = tags[index];
      const part = (name) => row.querySelector(`[data-part="${name}"]`);
      row.dataset.at = index;
      if (index === at) row.setAttribute('aria-current', 'true');
      part('title').textContent = titleOf(tags[index]) + (letter ? ` · ${chance} %` : '');
      part('name').textContent = floor.name || '–';
      part('rooms').textContent = say('eco_tower_map_summary', { rooms: floor.rooms.length, max: mostRooms });
      part('wrong').toggleAttribute('hidden', !isWrong(floor));
      if (isWrong(floor)) row.title = say('eco_tower_floor_invalid');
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
    list.classList.toggle('tower-floors__list--long', isLong);
    list.replaceChildren(...rows.reverse());
  }

  function healthAt(level) {
    const steep = Math.min(level - 1, STEEP_LEVELS);
    return HEALTH * (1 + growth / 100) ** steep * (1 + growth / 200) ** (level - 1 - steep);
  }

  function drawFacts(tags) {
    const floor = open();
    const write = (name, text) => {
      const line = find(`[data-shows="${name}"]`);
      line.textContent = text;
      line.hidden = !text;
    };
    const count = tags.at(-1).number;
    const depth = depthOfExit(floor);
    const { from, to } = levels(floors, tags, at);
    const [low, high] = [healthAt(from), healthAt(to)];
    write('status', isEmpty() ? say('eco_tower_map_status_generated') : say(loops ? 'eco_tower_map_status_then_loop' : 'eco_tower_map_status_then_generated', { floors: count }));
    write('count', say('eco_tower_floors_count', { cards: floors.length, floors: count, max: mostFloors }));
    write('summary', say('eco_tower_map_summary', { rooms: floor.rooms.length, max: mostRooms }));
    write('depth', depth === null ? say('eco_tower_map_no_path') : say('eco_tower_map_exit_depth', { rooms: depth }));
    write('levels', say('eco_tower_difficulty_estimate', { from, to, hpFrom: written(Math.round(low)), hpTo: written(Math.round(high)) }));
    const powers = floor.rooms.filter(({ type, powerPercent }) => isFought(type) && powerPercent !== 100).map(({ powerPercent }) => powerPercent);
    const top = Math.max(...powers) > 100 ? Math.max(...powers) : Math.min(...powers);
    const atTop = (health) => written(Math.round((health * top) / 100));
    write('powers', powers.length ? say('eco_tower_difficulty_power', { count: powers.length, factor: factorOf(top), hpFrom: atTop(low), hpTo: atTop(high) }) : '');
    find('[data-wrongs]').replaceChildren(...wrongs(floor, mostRooms).map(([name, values]) => Object.assign(document.createElement('li'), { textContent: say(name, values) })));
    const kinds = Map.groupBy(floor.rooms, ({ type }) => type);
    find('[data-kinds]').replaceChildren(...[...kinds].map(([type, rooms]) => {
      const kind = Object.assign(document.createElement('li'), { title: labelOf(type) });
      kind.dataset.type = type;
      kind.append(iconOf(type, 12), String(rooms.length));
      return kind;
    }));
    const wrong = floors.filter(isWrong).length;
    write('unsaved', wrong ? say('eco_tower_floors_invalid') : isEdited ? say('eco_tower_map_unsaved') : '');
    return wrong;
  }

  function drawTools(tags, wrong, deathsHere) {
    const floor = open();
    const counted = (types) => floor.rooms.filter(({ type }) => types.includes(type)).length;
    for (const button of all('[data-tool]')) {
      const { tool: type } = button.dataset;
      button.setAttribute('aria-pressed', String(type === tool));
      const count = button.querySelector('[data-placed]');
      if (count) count.textContent = counted([type]) ? `×${counted([type])}` : '';
    }
    for (const tab of all('[data-opens-family]')) {
      const types = all(`[data-family="${tab.dataset.opensFamily}"] [data-tool]`).map((button) => button.dataset.tool);
      tab.querySelector('[data-placed]').textContent = counted(types) || '';
    }
    for (const field of all('[data-floor]')) {
      const { floor: setting } = field.dataset;
      if (field.type === 'checkbox') field.checked = floor[setting];
      else field.value = floor[setting];
    }
    if (mayEdit) {
      // The mist brings its own fog, and gives the setting back once it is gone.
      const fog = find('[data-floor="fog"]');
      fog.checked = floor.fog || floor.modifier === 'MIST';
      fog.disabled = floor.modifier === 'MIST';
      fog.closest('label').title = say(fog.disabled ? 'eco_tower_fog_forced_tip' : 'eco_tower_fog_tip');
      const variant = find('[data-floor="variant"]');
      variant.disabled = at === 0;
      variant.closest('label').title = say(at === 0 ? 'eco_tower_floor_variant_first' : 'eco_tower_floor_variant_tip');
      const weight = find('[data-floor="weight"]').closest('.field');
      weight.hidden = !tags[at].letter;
      weight.querySelector('label').textContent = say('eco_tower_floor_weight', { chance: tags[at].chance });
      find('[data-shows="floor-name"]').textContent = titleOf(tags[at]);
      const chip = find('[data-sample]');
      chip.hidden = !sample;
      if (sample) {
        chip.dataset.type = sample.type;
        // One the page doesn't know, read from a file, is shown as it is written.
        const traits = sample.traits.map((trait) => all('[data-room="traits"]').find(({ value }) => value === trait)?.closest('label').textContent.trim() ?? trait);
        const power = isFought(sample.type) && sample.powerPercent !== 100 ? factorOf(sample.powerPercent) : '';
        chip.querySelector('span').textContent = [labelOf(sample.type), sample.foe, power, traits.join(', ')].filter(Boolean).join(' · ');
      }
    }
    const total = Object.values(deathsHere).reduce((sum, count) => sum + count, 0);
    const isBare = !floor.rooms.length;
    const isFull = floors.length >= mostFloors;
    const off = {
      undo: !past.length, redo: !future.length, 'flip-x': isBare, 'flip-y': isBare, rotate: isBare, export: isBare,
      deaths: !total, preview: isBare || wrongs(floor, mostRooms).length > 0, add: isFull, duplicate: isFull,
      up: at === floors.length - 1, down: at === 0, save: wrong > 0,
    };
    for (const button of all('[data-does]')) button.disabled = Boolean(off[button.dataset.does]) || 'busy' in button.dataset;
    const deathsButton = find('[data-does="deaths"]');
    if (deathsButton) {
      deathsButton.setAttribute('aria-pressed', String(showsDeaths));
      deathsButton.querySelector('span').textContent = say('eco_tower_death_map', { count: total });
    }
    find('[data-long-tower]').hidden = floors.length === 1;
    find('[data-jumps]').max = tags.at(-1).number;
    const next = find('[data-does="next-wrong"]');
    next.hidden = !wrong;
    next.querySelector('span').textContent = wrong;
  }

  function drawRoom() {
    const room = picked();
    find('[data-room-panel]').hidden = !room;
    find('[data-no-room]').hidden = Boolean(room);
    if (!room) return;
    const { type } = room;
    const head = find('[data-room-name]');
    head.dataset.type = type;
    head.replaceChildren(iconOf(type, 16), labelOf(type));
    find('[data-shows="room-place"]').textContent = `${room.x},${room.y}`;
    for (const line of all('[data-room-hint]')) line.textContent = hintOf(type);
    for (const part of all('[data-for]')) part.hidden = !part.dataset.for.split(' ').includes(type);
    find('[data-no-option]').hidden = all('[data-for]').some((part) => !part.hidden && 'option' in part.dataset);
    const sampled = find('[data-does="pick-sample"]');
    if (sampled) sampled.hidden = isSingle(type);
    if (holdsFoe(type)) {
      const bosses = type === 'BOSS' || type === 'COLLAPSE';
      const choices = foes.filter(({ isBoss }) => isBoss === bosses);
      // One that is gone stays picked.
      if (room.foe && !choices.some(({ name }) => name === room.foe)) choices.push({ name: room.foe, label: room.foe });
      find('[data-room="foe"]').replaceChildren(new Option(say('eco_tower_map_foe_random'), ''), ...choices.map(({ name, label }) => new Option(label, name)));
    }
    for (const field of all('[data-room]')) {
      const value = room[field.dataset.room];
      if (field.type === 'radio') field.checked = field.value === String(value);
      else if (field.type !== 'checkbox') field.value = value ?? '';
      else field.checked = Array.isArray(value) ? value.includes(field.value) : value;
    }
    for (const trait of all('[data-room="traits"]')) trait.disabled = !trait.checked && room.traits.length >= MOST_TRAITS;
    find('[data-shows="power"]').textContent = factorOf(room.powerPercent);
    find('[data-power-reward]').hidden = room.powerPercent === 100;
    find('[data-shows="power-reward"]').textContent = say('eco_tower_map_power_reward', { factor: factorOf(room.powerPercent) });
    find('[data-shows="patrol"]').textContent = say('eco_tower_map_wander_hint', { rooms: type === 'WANDERER' ? patrolled(room, occupied(open())).size : 0 });
    find('[data-shows="collapse"]').textContent = say('eco_tower_map_collapse_hint', { shortest: depthOfExit(open()) ?? 0 });
  }

  let isAsked = false;
  /** Once for all the changes of a moment. */
  function draw() {
    if (isAsked) return;
    isAsked = true;
    requestAnimationFrame(() => {
      isAsked = false;
      drawAll();
    });
  }

  function drawAll() {
    const tags = numbered(floors);
    const deathsHere = deaths[keyOf(open())] ?? {};
    drawMap(deathsHere);
    drawList(tags);
    drawTools(tags, drawFacts(tags), deathsHere);
    drawRoom();
    if (isFollowed) follow();
  }

  const key = /mac|iphone|ipad/i.test(navigator.platform) ? '⌘' : 'Ctrl';
  for (const element of all('[data-names-key]')) {
    if (element.title) element.title = element.title.replaceAll('{mod}', key);
    for (const node of element.childNodes) if (node.nodeType === Node.TEXT_NODE) node.data = node.data.replaceAll('{mod}', key);
  }
  drawAll();
}

// The section it is in is drawn again in place.
let current = null;
function dress() {
  const editor = document.querySelector('[data-tower-editor]');
  if (editor === (current?.editor ?? null)) return;
  current?.leaves.abort();
  current = editor && { editor, leaves: new AbortController() };
  if (editor) edit(editor, current.leaves.signal);
}
dress();
document.addEventListener('kotbo:added', dress);
