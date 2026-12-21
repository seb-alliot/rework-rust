// The rules of a drawn floor, with nothing of the page: what touches what, what is
// missing, how hard it is. The bot has the same ones (`rpgTowerMap.ts`) and checks
// a floor again when it is saved. Two rooms side by side open on each other, an
// empty cell is a wall, and the guardian fills four cells.
const ENTRIES = ['START', 'WELL', 'ENTRANCE'];
const EXITS = ['BOSS', 'STAIRS', 'GATE', 'EXIT', 'COLLAPSE', 'TOLL'];
const WALKABLE = ['EMPTY', 'WANDERER', 'MONSTER', 'ELITE', 'AMBUSH', 'TRAP'];
const FOUGHT = ['MONSTER', 'ELITE', 'BOSS', 'TRIAL', 'AMBUSH', 'COLLAPSE', 'WANDERER', 'PRISONER'];
const OTHERS = ['CHEST', 'MIMIC', 'CAMPFIRE', 'MERCHANT', 'MERCENARY', 'MENTOR', 'ORACLE', 'FOUNTAIN', 'SHRINE', 'EVENT', 'TRAP', 'WARP_A', 'WARP_B', 'SEAL', 'EMPTY'];
const TYPES = new Set([...ENTRIES, ...EXITS, ...FOUGHT, ...OTHERS]);
const WELLS = { min: 2, max: 4 };
const ENTRANCES = { min: 2, max: 3 };
const SIDES = [[0, -1], [1, 0], [0, 1], [-1, 0]];

/** Worked out once: a floor is replaced when it changes, never written in. */
function once(work) {
  const kept = new WeakMap();
  return (floor, ...rest) => {
    if (!kept.has(floor)) kept.set(floor, work(floor, ...rest));
    return kept.get(floor);
  };
}

export const OFFERS = ['POTION', 'HEAL', 'GEAR'];
/** How likely a floor is to be drawn among those of its number. */
export const WEIGHT = { min: 1, max: 100, usual: 10 };

export const isEntry = (type) => ENTRIES.includes(type);
export const isExit = (type) => EXITS.includes(type);
export const isWarp = (type) => type === 'WARP_A' || type === 'WARP_B';
/** Whether someone is fought there, whose strength can be set. */
export const isFought = (type) => FOUGHT.includes(type);
export const holdsFoe = (type) => isFought(type) && type !== 'TRIAL' && type !== 'AMBUSH';
export const within = (value, { min, max }) => Math.min(max, Math.max(min, value));

export const newRoom = (x, y, type) => ({
  id: `${x}-${y}`, x, y, type,
  foe: null, chest: 'BOTH', healPercent: 35, offers: [...OFFERS], pricePercent: 100, traits: [],
  powerPercent: 100, powerReward: false, waves: 3, trialReward: true, collapseSteps: 10, tollGold: 60,
  wanderRadius: 3, captive: 'RANDOM', mechanic: 'RANDOM', event: 'RANDOM', key: false,
});

/** `room` moved to a cell, with its settings. */
export const copyOf = (room, x = room.x, y = room.y) => ({
  ...newRoom(x, y, room.type), ...room, id: `${x}-${y}`, x, y, offers: [...(room.offers ?? OFFERS)], traits: [...(room.traits ?? [])],
});

export const newFloor = (given = {}) => ({
  name: '', fog: true, modifier: 'NONE', theme: 'AUTO', variant: false, weight: WEIGHT.usual, width: 7, height: 7, rooms: [], ...given,
});

/** A saved floor that says nothing of its fog has none. */
export const cloneOf = (floor) => ({ ...newFloor({ fog: false }), ...floor, rooms: floor.rooms.map((room) => copyOf(room)) });

export function example() {
  const rooms = [
    [3, 8, 'START'], [3, 7, 'MONSTER'], [3, 6, 'MONSTER'], [3, 5, 'CAMPFIRE'], [2, 5, 'MONSTER'], [1, 5, 'CHEST'], [4, 5, 'ELITE'],
    [5, 5, 'MERCHANT'], [3, 4, 'EVENT'], [2, 2, 'BOSS'], [4, 4, 'MONSTER'], [5, 4, 'SHRINE'], [6, 4, 'MONSTER'],
  ].map(([x, y, type]) => newRoom(x, y, type));
  return { width: 9, height: 9, rooms: [...rooms, { ...newRoom(7, 4, 'CHEST'), chest: 'GEAR' }] };
}

export const cellsOf = ({ x, y, type }) => (type === 'BOSS' ? [[x, y], [x + 1, y], [x, y + 1], [x + 1, y + 1]] : [[x, y]]);

/** The room of each cell, by `x,y`. */
export const occupied = once((floor) =>
  new Map(floor.rooms.flatMap((room) => cellsOf(room).map(([x, y]) => [`${x},${y}`, room]))));

/** Those on the four sides of `room`. */
function besides(room, cells) {
  const found = new Map();
  for (const [x, y] of cellsOf(room)) {
    for (const [right, down] of SIDES) {
      const other = cells.get(`${x + right},${y + down}`);
      if (other && other !== room) found.set(other.id, other);
    }
  }
  return [...found.values()];
}

/** Those `room` opens on: its sides, and the other end of a portal. */
function openedBy(room, floor, cells) {
  const twin = isWarp(room.type) && floor.rooms.find(({ type }) => isWarp(type) && type !== room.type);
  return twin ? [...new Set([...besides(room, cells), twin])] : besides(room, cells);
}

/** How many rooms away each one is from `starts`, by id; those out of reach are missing. */
function walk(starts, next) {
  const far = new Map(starts.map((room) => [room.id, 0]));
  const queue = [...starts];
  for (const room of queue) {
    for (const other of next(room, far.get(room.id))) {
      if (far.has(other.id)) continue;
      far.set(other.id, far.get(room.id) + 1);
      queue.push(other);
    }
  }
  return far;
}

/** From the closest entry. */
export const distances = once((floor) => {
  const cells = occupied(floor);
  return walk(floor.rooms.filter(({ type }) => isEntry(type)), (room) => openedBy(room, floor, cells));
});

/** The pairs of rooms side by side, once each. */
export function corridors(floor) {
  const cells = occupied(floor);
  return floor.rooms.flatMap((room) => besides(room, cells).filter(({ id }) => room.id < id).map((other) => [room, other]));
}

/** Where a wandering monster may go, by id. */
export function patrolled(room, cells) {
  const around = walk([room], (from, far) => (far < room.wanderRadius ? besides(from, cells) : []));
  return new Set([...new Set(cells.values())].filter(({ id, type }) => around.has(id) && WALKABLE.includes(type)).map(({ id }) => id));
}

/** The exit, reached the shortest way; `null` when it can't be. */
export function depthOfExit(floor) {
  const far = distances(floor);
  const depths = floor.rooms.filter(({ id, type }) => isExit(type) && far.has(id)).map(({ id }) => far.get(id));
  return depths.length ? Math.min(...depths) : null;
}

const counted = (floor, type) => floor.rooms.filter((room) => room.type === type).length;

function wrongEntries(floor) {
  const [starts, wells, entrances] = ENTRIES.map((type) => counted(floor, type));
  const kinds = [starts, wells, entrances].filter(Boolean).length;
  if (kinds > 1) return [['eco_tower_map_entry_mixed']];
  if (kinds === 0 || starts > 1) return [['eco_tower_map_need_start']];
  if (wells && within(wells, WELLS) !== wells) return [['eco_tower_map_wells_count', WELLS]];
  if (entrances && within(entrances, ENTRANCES) !== entrances) return [['eco_tower_map_entrances_count', ENTRANCES]];
  return [];
}

function wrongExits(floor) {
  const exits = floor.rooms.filter(({ type }) => isExit(type));
  const keys = floor.rooms.filter(({ key }) => key).length;
  const seals = counted(floor, 'SEAL');
  const exit = exits.length === 1 ? exits[0].type : null;
  return [
    [exits.length === 0, 'eco_tower_map_need_exit'],
    [exits.length > 1, 'eco_tower_map_one_exit'],
    [exit === 'STAIRS' && !keys, 'eco_tower_map_stairs_need_key'],
    [exit !== 'STAIRS' && keys, 'eco_tower_map_keys_without_stairs'],
    [exit === 'GATE' && !seals, 'eco_tower_map_gate_need_seal'],
    [exit !== 'GATE' && seals, 'eco_tower_map_seals_without_gate'],
    [counted(floor, 'WARP_A') !== counted(floor, 'WARP_B'), 'eco_tower_map_warp_pair'],
  ].filter(([isWrong]) => isWrong).map(([, name]) => [name]);
}

/** What stops the bot from taking the floor: names of texts, with their values. */
export const wrongs = once((floor, mostRooms) => {
  const far = distances(floor);
  const entries = wrongEntries(floor);
  const lost = floor.rooms.filter(({ id }) => !far.has(id)).length;
  const isBare = floor.rooms.some(({ type, offers }) => type === 'MERCHANT' && !offers.length);
  return [
    ...entries,
    ...wrongExits(floor),
    ...(!entries.length && lost ? [['eco_tower_map_unreachable', { count: lost }]] : []),
    ...(isBare ? [['eco_tower_map_empty_merchant']] : []),
    ...(floor.rooms.length > mostRooms ? [['eco_tower_map_too_many', { max: mostRooms }]] : []),
  ];
});

/** The number of each floor, its letter and its chance when others share that number. */
export function numbered(floors) {
  let number = 0;
  let rank = 0;
  const tags = floors.map(({ variant }, at) => {
    if (at === 0 || !variant) [number, rank] = [number + 1, 0];
    else rank += 1;
    return { number, letter: String.fromCharCode(65 + rank) };
  });
  return tags.map((tag, at) => {
    const same = floors.filter((_, other) => tags[other].number === tag.number);
    const total = same.reduce((sum, { weight }) => sum + weight, 0);
    return { number: tag.number, letter: same.length > 1 ? tag.letter : '', chance: Math.round((floors[at].weight / total) * 100) };
  });
}

/** The levels its monsters have: for who runs to every exit, and for who sees everything. */
export function levels(floors, tags, at) {
  const spanOf = (floor) => ({
    shortest: depthOfExit(floor) ?? 0,
    rooms: floor.rooms.filter(({ type }) => !isEntry(type) && type !== 'EMPTY').length,
  });
  const below = new Map();
  floors.forEach((floor, other) => {
    const { number } = tags[other];
    if (number >= tags[at].number) return;
    const span = spanOf(floor);
    const seen = below.get(number) ?? { shortest: Infinity, rooms: 0 };
    below.set(number, { shortest: Math.min(seen.shortest, span.shortest), rooms: Math.max(seen.rooms, span.rooms) });
  });
  const spans = [...below.values()];
  const from = spans.reduce((sum, { shortest }) => sum + shortest, 1);
  return { from, to: spans.reduce((sum, { rooms }) => sum + rooms, 1) + spanOf(floors[at]).rooms };
}

/** Mirrored (`flip-x`, `flip-y`) or turned (`rotate`): the guardian is held by its first cell. */
export function turned(floor, how) {
  const { width, height } = floor;
  const rooms = floor.rooms.map((room) => {
    const more = room.type === 'BOSS' ? 1 : 0;
    if (how === 'flip-x') return copyOf(room, width - 1 - room.x - more, room.y);
    if (how === 'flip-y') return copyOf(room, room.x, height - 1 - room.y - more);
    return copyOf(room, height - 1 - room.y - more, room.x);
  });
  return how === 'rotate' ? { width: height, height: width, rooms } : { rooms };
}

/** As the bot's `towerLayoutKey`: a floor drawn again starts with no death. */
export function keyOf({ width, height, rooms }) {
  const text = `${width}x${height}|${rooms.map(({ x, y, type }) => `${x},${y}:${type}`).sort().join(';')}`;
  let hash = 0x811c9dc5;
  for (let at = 0; at < text.length; at++) hash = Math.imul(hash ^ text.charCodeAt(at), 0x01000193);
  return (hash >>> 0).toString(36);
}

const LONGEST_NAME = 100;
const MOST_LISTED = 10;

/** A room of a file with the settings a room has, each of its kind: anything can be written in a file. */
function roomOf(entry) {
  const room = newRoom(entry.x, entry.y, entry.type);
  for (const [name, usual] of Object.entries(room)) {
    const given = entry[name];
    if (['id', 'x', 'y', 'type'].includes(name)) continue;
    if (name === 'foe') room.foe = typeof given === 'string' && given ? given.slice(0, LONGEST_NAME) : null;
    else if (name === 'offers') room.offers = Array.isArray(given) ? OFFERS.filter((offer) => given.includes(offer)) : usual;
    else if (Array.isArray(usual)) room[name] = Array.isArray(given) ? given.filter((one) => typeof one === 'string').slice(0, MOST_LISTED) : usual;
    else if (typeof usual === 'number') room[name] = Number.isFinite(given) ? given : usual;
    else if (typeof given === typeof usual) room[name] = typeof given === 'string' ? given.slice(0, LONGEST_NAME) : given;
  }
  return room;
}

/** A floor read from a file; throws when it isn't one. `known`: the names a floor can use. */
export function read(raw, { size, mostRooms, modifiers, themes }) {
  const isSize = (value) => Number.isInteger(value) && within(value, size) === value;
  if (!Array.isArray(raw?.rooms) || raw.rooms.length > mostRooms || !isSize(raw.width) || !isSize(raw.height)) throw new Error('not a floor');
  const taken = new Set();
  const rooms = [];
  for (const entry of raw.rooms) {
    if (!TYPES.has(entry?.type) || !Number.isInteger(entry.x) || !Number.isInteger(entry.y)) continue;
    const room = roomOf(entry);
    const cells = cellsOf(room);
    // Out of the floor, or on another one: the first keeps its place.
    if (cells.some(([x, y]) => x < 0 || y < 0 || x >= raw.width || y >= raw.height || taken.has(`${x},${y}`))) continue;
    for (const cell of cells) taken.add(cell.join());
    rooms.push(room);
  }
  return newFloor({
    name: typeof raw.name === 'string' ? raw.name.slice(0, 40) : '',
    fog: raw.fog === true,
    modifier: modifiers.includes(raw.modifier) ? raw.modifier : 'NONE',
    theme: themes.includes(raw.theme) ? raw.theme : 'AUTO',
    variant: raw.variant === true,
    weight: Number.isInteger(raw.weight) ? within(raw.weight, WEIGHT) : WEIGHT.usual,
    width: raw.width,
    height: raw.height,
    rooms,
  });
}
