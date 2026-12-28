// The editor of the floors: `components/rpg/tower/map_editor.html`. A floor is
// replaced at each change, never written in: that is what undoing gives back.
//   data-does="undo"     what a button does, `DOES` below
//   data-tool="BOSS"     what the pointer puts down
//   data-floor="name"    a setting of the open floor
//   data-room="foe"      a setting of the picked room; `data-for`: the rooms it is for
//   data-shows="depth"   a line written here
import { asks } from 'kotbo/notices';
import { saveFile } from 'kotbo/save-file';
import {
  cloneOf,
  example,
  keyOf,
  newFloor,
  numbered,
  occupied,
  turned,
  within,
  wrongs,
} from 'kotbo/tower-floors';
import { addPainting } from './map_editor/painting.js';
import { addFiles } from './map_editor/files.js';
import { addSettings } from './map_editor/settings.js';
import { addMapDrawing } from './map_editor/map_drawing.js';
import { addPanels } from './map_editor/panels.js';

const MOST_UNDONE = 50;

/** Brings `editor` to life, until `signal` says it is gone. */
function edit(editor, signal) {
  // What the modules of `map_editor/` share: the floors, what is picked, and what each can do.
  const tower = {};

  const { floors: saved, foes, deaths, growth, loops, mayEdit, size, mostRooms, mostFloors, texts } = JSON.parse(editor.querySelector('[data-editor-data]').textContent);
  const find = (selector) => editor.querySelector(selector);
  const all = (selector) => [...editor.querySelectorAll(selector)];
  const map = find('[data-map]');
  const list = find('[data-floors]');

  const written = (value) => value.toLocaleString(document.documentElement.lang);
  const say = (name, values = {}) => texts[name].replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole);
  const limits = { size, mostRooms, modifiers: valuesOf('modifier'), themes: valuesOf('theme') };

  tower.floors = saved.length ? saved.map(cloneOf) : [newFloor()];
  tower.at = 0;
  tower.tool = 'MONSTER';
  /** A room whose settings are painted with its kind. */
  tower.sample = null;
  tower.pickedId = null;
  tower.past = [];
  tower.future = [];
  tower.isEdited = false;
  tower.showsDeaths = false;
  /** The press of the pointer: `erases`, `paints`, its `corner` and `end` when it fills a zone. */
  tower.stroke = null;
  let isFollowed = true;

  const open = () => tower.floors[tower.at];
  const picked = () => open().rooms.find(({ id }) => id === tower.pickedId);
  const roomAt = (x, y) => occupied(open()).get(`${x},${y}`);
  const isEmpty = () => tower.floors.length === 1 && open().rooms.length === 0;
  const isWrong = (floor) => !isEmpty() && wrongs(floor, mostRooms).length > 0;
  const labelOf = (type) => find(`[data-tool="${type}"] b`).textContent;
  const hintOf = (type) => find(`[data-tool="${type}"]`).title;

  function valuesOf(setting) {
    return [...find(`[data-floor="${setting}"]`).options].map(({ value }) => value);
  }

  // What changes.

  function remember() {
    tower.past = [...tower.past.slice(1 - MOST_UNDONE), open()];
    tower.future = [];
  }

  function replace(floor) {
    tower.floors = tower.floors.with(tower.at, floor);
    tower.isEdited = true;
    if (!picked()) tower.pickedId = null;
    draw();
  }

  /** The open floor with `changes`, that can be undone. */
  function change(changes) {
    remember();
    replace({ ...open(), ...changes });
  }

  function changeRoom(changes) {
    change({ rooms: open().rooms.map((room) => (room.id === tower.pickedId ? { ...room, ...changes } : room)) });
  }

  function undo(from, to) {
    const floor = from.pop();
    if (!floor) return;
    to.push(open());
    replace(floor);
  }

  /** The floors `next`, the one at `index` open. */
  function show(next, index, hasChanged = true) {
    if (!hasChanged && index === tower.at) return;
    // The first one opens the tower: it is a variant of nothing.
    tower.floors = next[0].variant ? next.with(0, { ...next[0], variant: false }) : next;
    if (hasChanged) tower.isEdited = true;
    tower.at = within(index, { min: 0, max: tower.floors.length - 1 });
    [tower.past, tower.future, tower.pickedId] = [[], [], null];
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

  Object.assign(tower, {
    editor, foes, growth, loops, mayEdit, mostRooms, mostFloors, find, all, map, list,
    written, say, limits, open, picked, roomAt, isEmpty, isWrong, labelOf, hintOf, remember,
    replace, change, changeRoom, show, draw,
  });
  addPainting(tower);
  addFiles(tower);
  addSettings(tower);
  addMapDrawing(tower);
  addPanels(tower);

  // The buttons.

  const clear = () => change({ rooms: [] });
  const turn = (how) => () => open().rooms.length && change(turned(open(), how));

  function move(by) {
    const next = [...tower.floors];
    [next[tower.at], next[tower.at + by]] = [next[tower.at + by], next[tower.at]];
    show(next, tower.at + by);
  }

  async function removeFloor() {
    if (tower.floors.length === 1) return clear();
    const question = [say('eco_tower_floor_delete_confirm', { floor: tower.titleOf(numbered(tower.floors)[tower.at]) }), say('eco_tower_floor_delete_confirm_desc')];
    if (await asks(question.join('\n'), { tone: 'danger' })) show(tower.floors.toSpliced(tower.at, 1), tower.at);
  }

  function jump() {
    const number = find('[data-jumps]').valueAsNumber;
    if (!Number.isInteger(number) || number < 1) return;
    const index = numbered(tower.floors).findIndex((tag) => tag.number === number);
    show(tower.floors, index < 0 ? tower.floors.length - 1 : index, false);
  }

  /** Sends `fields` with the form `name` of the editor: whether it went through. A refusal
   * is said by `swapped_forms.js`. */
  function sendFloors(name, fields) {
    const form = find(`[data-sent-floors="${name}"]`);
    form.addEventListener('htmx:configRequest', ({ detail }) => {
      for (const [field, value] of Object.entries(fields)) detail.formData.set(field, value);
    }, { once: true });
    return new Promise((resolve) => {
      form.addEventListener('htmx:afterRequest', ({ detail }) => resolve(detail.successful), { once: true });
      form.requestSubmit();
    });
  }
  const asFile = (content) => new File([JSON.stringify(content)], 'floors.json', { type: 'application/json' });

  async function whileBusy(button, work) {
    button.dataset.busy = '';
    draw();
    await work();
    delete button.dataset.busy;
    draw();
  }

  const DOES = {
    undo: () => undo(tower.past, tower.future),
    redo: () => undo(tower.future, tower.past),
    example: () => change(example()),
    clear,
    'flip-x': turn('flip-x'),
    'flip-y': turn('flip-y'),
    rotate: turn('rotate'),
    export: () => saveFile(`tour-etage-${tower.at + 1}.json`, JSON.stringify(open(), null, 2), 'application/json'),
    deaths: () => {
      tower.showsDeaths = !tower.showsDeaths;
      draw();
    },
    preview: (button) => whileBusy(button, async () => {
      const isDrawn = await sendFloors('tower_preview', { layout: asFile(open()), floor: numbered(tower.floors)[tower.at].number });
      if (isDrawn) document.getElementById('floor-preview').showModal();
    }),
    'drop-sample': () => tower.pickTool(tower.tool),
    'pick-sample': () => tower.pickSample(picked()),
    add: () => show([...tower.floors, newFloor({ width: open().width, height: open().height })], tower.floors.length),
    duplicate: () => show(tower.floors.toSpliced(tower.at + 1, 0, cloneOf(open())), tower.at + 1),
    up: () => move(1),
    down: () => move(-1),
    remove: removeFloor,
    'export-all': () => saveFile('tour.json', JSON.stringify({ floors: tower.floors }), 'application/json'),
    jump,
    'next-wrong': () => {
      const order = tower.floors.map((_, index) => (tower.at + 1 + index) % tower.floors.length);
      show(tower.floors, order.find((index) => isWrong(tower.floors[index])) ?? tower.at, false);
    },
    // Nothing drawn: the tower makes its own floors. Once saved, the page is drawn again.
    save: (button) => whileBusy(button, () => sendFloors('tower_floors', { floors: asFile(isEmpty() ? [] : tower.floors) })),
  };

  editor.addEventListener('click', ({ target }) => {
    const button = target.closest('button');
    if (!button) return;
    const { does, tool: type, opensFamily, at: index } = button.dataset;
    if (does) DOES[does](button);
    else if (type) tower.pickTool(type);
    else if (opensFamily) tower.openFamily(opensFamily);
    else if (index) show(tower.floors, Number(index), false);
  });

  document.addEventListener('keydown', (event) => {
    if (event.target.matches('[data-jumps]') && event.key === 'Enter') return jump();
    if (event.target.closest('input:not([type="radio"], [type="checkbox"]), textarea, select, dialog')) return;
    if (!mayEdit) return;
    const key = event.key.toLowerCase();
    const isOurs = event.ctrlKey || event.metaKey;
    if (isOurs && key === 'z') (event.shiftKey ? DOES.redo : DOES.undo)();
    else if (isOurs && key === 'y') DOES.redo();
    else if (event.key === 'Delete' && picked()) change({ rooms: open().rooms.filter(({ id }) => id !== tower.pickedId) });
    else if (event.key === 'Escape') {
      tower.pickedId = null;
      tower.stroke = null;
      draw();
      return;
    } else return;
    event.preventDefault();
  }, { signal });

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
    const tags = numbered(tower.floors);
    const deathsHere = deaths[keyOf(open())] ?? {};
    tower.drawMap(deathsHere);
    tower.drawList(tags);
    tower.drawTools(tags, tower.drawFacts(tags), deathsHere);
    tower.drawRoom();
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
