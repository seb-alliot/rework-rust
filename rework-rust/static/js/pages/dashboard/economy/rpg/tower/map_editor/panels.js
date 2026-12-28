// What is said of the floor, its tools, and the settings of the picked room.
import { depthOfExit, holdsFoe, isFought, levels, occupied, patrolled, wrongs } from 'kotbo/tower-floors';

const MOST_TRAITS = 2;
// The strength of a usual monster; it grows half as fast after this level.
const HEALTH = 70;
const STEEP_LEVELS = 24;

export function addPanels(tower) {
  function healthAt(level) {
    const steep = Math.min(level - 1, STEEP_LEVELS);
    return HEALTH * (1 + tower.growth / 100) ** steep * (1 + tower.growth / 200) ** (level - 1 - steep);
  }

  function drawFacts(tags) {
    const floor = tower.open();
    const write = (name, text) => {
      const line = tower.find(`[data-shows="${name}"]`);
      line.textContent = text;
      line.hidden = !text;
    };
    const count = tags.at(-1).number;
    const depth = depthOfExit(floor);
    const { from, to } = levels(tower.floors, tags, tower.at);
    const [low, high] = [healthAt(from), healthAt(to)];
    write('status', tower.isEmpty() ? tower.say('eco_tower_map_status_generated') : tower.say(tower.loops ? 'eco_tower_map_status_then_loop' : 'eco_tower_map_status_then_generated', { floors: count }));
    write('count', tower.say('eco_tower_floors_count', { cards: tower.floors.length, floors: count, max: tower.mostFloors }));
    write('summary', tower.say('eco_tower_map_summary', { rooms: floor.rooms.length, max: tower.mostRooms }));
    write('depth', depth === null ? tower.say('eco_tower_map_no_path') : tower.say('eco_tower_map_exit_depth', { rooms: depth }));
    write('levels', tower.say('eco_tower_difficulty_estimate', { from, to, hpFrom: tower.written(Math.round(low)), hpTo: tower.written(Math.round(high)) }));
    const powers = floor.rooms.filter(({ type, powerPercent }) => isFought(type) && powerPercent !== 100).map(({ powerPercent }) => powerPercent);
    const top = Math.max(...powers) > 100 ? Math.max(...powers) : Math.min(...powers);
    const atTop = (health) => tower.written(Math.round((health * top) / 100));
    write('powers', powers.length ? tower.say('eco_tower_difficulty_power', { count: powers.length, factor: tower.factorOf(top), hpFrom: atTop(low), hpTo: atTop(high) }) : '');
    tower.find('[data-wrongs]').replaceChildren(...wrongs(floor, tower.mostRooms).map(([name, values]) => Object.assign(document.createElement('li'), { textContent: tower.say(name, values) })));
    const kinds = Map.groupBy(floor.rooms, ({ type }) => type);
    tower.find('[data-kinds]').replaceChildren(...[...kinds].map(([type, rooms]) => {
      const kind = Object.assign(document.createElement('li'), { title: tower.labelOf(type) });
      kind.dataset.type = type;
      kind.append(tower.iconOf(type, 12), String(rooms.length));
      return kind;
    }));
    const wrong = tower.floors.filter(tower.isWrong).length;
    write('unsaved', wrong ? tower.say('eco_tower_floors_invalid') : tower.isEdited ? tower.say('eco_tower_map_unsaved') : '');
    return wrong;
  }

  function drawTools(tags, wrong, deathsHere) {
    const floor = tower.open();
    const counted = (types) => floor.rooms.filter(({ type }) => types.includes(type)).length;
    for (const button of tower.all('[data-tool]')) {
      const { tool: type } = button.dataset;
      button.setAttribute('aria-pressed', String(type === tower.tool));
      const count = button.querySelector('[data-placed]');
      if (count) count.textContent = counted([type]) ? `×${counted([type])}` : '';
    }
    for (const tab of tower.all('[data-opens-family]')) {
      const types = tower.all(`[data-family="${tab.dataset.opensFamily}"] [data-tool]`).map((button) => button.dataset.tool);
      tab.querySelector('[data-placed]').textContent = counted(types) || '';
    }
    for (const field of tower.all('[data-floor]')) {
      const { floor: setting } = field.dataset;
      if (field.type === 'checkbox') field.checked = floor[setting];
      else field.value = floor[setting];
    }
    if (tower.mayEdit) {
      // The mist brings its own fog, and gives the setting back once it is gone.
      const fog = tower.find('[data-floor="fog"]');
      fog.checked = floor.fog || floor.modifier === 'MIST';
      fog.disabled = floor.modifier === 'MIST';
      fog.closest('label').title = tower.say(fog.disabled ? 'eco_tower_fog_forced_tip' : 'eco_tower_fog_tip');
      const variant = tower.find('[data-floor="variant"]');
      variant.disabled = tower.at === 0;
      variant.closest('label').title = tower.say(tower.at === 0 ? 'eco_tower_floor_variant_first' : 'eco_tower_floor_variant_tip');
      const weight = tower.find('[data-floor="weight"]').closest('.field');
      weight.hidden = !tags[tower.at].letter;
      weight.querySelector('label').textContent = tower.say('eco_tower_floor_weight', { chance: tags[tower.at].chance });
      tower.find('[data-shows="floor-name"]').textContent = tower.titleOf(tags[tower.at]);
      const chip = tower.find('[data-sample]');
      chip.hidden = !tower.sample;
      if (tower.sample) {
        chip.dataset.type = tower.sample.type;
        // One the page doesn't know, read from a file, is shown as it is written.
        const traits = tower.sample.traits.map((trait) => tower.all('[data-room="traits"]').find(({ value }) => value === trait)?.closest('label').textContent.trim() ?? trait);
        const power = isFought(tower.sample.type) && tower.sample.powerPercent !== 100 ? tower.factorOf(tower.sample.powerPercent) : '';
        chip.querySelector('span').textContent = [tower.labelOf(tower.sample.type), tower.sample.foe, power, traits.join(', ')].filter(Boolean).join(' · ');
      }
    }
    const total = Object.values(deathsHere).reduce((sum, count) => sum + count, 0);
    const isBare = !floor.rooms.length;
    const isFull = tower.floors.length >= tower.mostFloors;
    const off = {
      undo: !tower.past.length, redo: !tower.future.length, 'flip-x': isBare, 'flip-y': isBare, rotate: isBare, export: isBare,
      deaths: !total, preview: isBare || wrongs(floor, tower.mostRooms).length > 0, add: isFull, duplicate: isFull,
      up: tower.at === tower.floors.length - 1, down: tower.at === 0, save: wrong > 0,
    };
    for (const button of tower.all('[data-does]')) button.disabled = Boolean(off[button.dataset.does]) || 'busy' in button.dataset;
    const deathsButton = tower.find('[data-does="deaths"]');
    if (deathsButton) {
      deathsButton.setAttribute('aria-pressed', String(tower.showsDeaths));
      deathsButton.querySelector('span').textContent = tower.say('eco_tower_death_map', { count: total });
    }
    tower.find('[data-long-tower]').hidden = tower.floors.length === 1;
    tower.find('[data-jumps]').max = tags.at(-1).number;
    const next = tower.find('[data-does="next-wrong"]');
    next.hidden = !wrong;
    next.querySelector('span').textContent = wrong;
  }

  function drawRoom() {
    const room = tower.picked();
    tower.find('[data-room-panel]').hidden = !room;
    tower.find('[data-no-room]').hidden = Boolean(room);
    if (!room) return;
    const { type } = room;
    const head = tower.find('[data-room-name]');
    head.dataset.type = type;
    head.replaceChildren(tower.iconOf(type, 16), tower.labelOf(type));
    tower.find('[data-shows="room-place"]').textContent = `${room.x},${room.y}`;
    for (const line of tower.all('[data-room-hint]')) line.textContent = tower.hintOf(type);
    for (const part of tower.all('[data-for]')) part.hidden = !part.dataset.for.split(' ').includes(type);
    tower.find('[data-no-option]').hidden = tower.all('[data-for]').some((part) => !part.hidden && 'option' in part.dataset);
    const sampled = tower.find('[data-does="pick-sample"]');
    if (sampled) sampled.hidden = tower.isSingle(type);
    if (holdsFoe(type)) {
      const bosses = type === 'BOSS' || type === 'COLLAPSE';
      const choices = tower.foes.filter(({ isBoss }) => isBoss === bosses);
      // One that is gone stays picked.
      if (room.foe && !choices.some(({ name }) => name === room.foe)) choices.push({ name: room.foe, label: room.foe });
      tower.find('[data-room="foe"]').replaceChildren(new Option(tower.say('eco_tower_map_foe_random'), ''), ...choices.map(({ name, label }) => new Option(label, name)));
    }
    for (const field of tower.all('[data-room]')) {
      const value = room[field.dataset.room];
      if (field.type === 'radio') field.checked = field.value === String(value);
      else if (field.type !== 'checkbox') field.value = value ?? '';
      else field.checked = Array.isArray(value) ? value.includes(field.value) : value;
    }
    for (const trait of tower.all('[data-room="traits"]')) trait.disabled = !trait.checked && room.traits.length >= MOST_TRAITS;
    tower.find('[data-shows="power"]').textContent = tower.factorOf(room.powerPercent);
    tower.find('[data-power-reward]').hidden = room.powerPercent === 100;
    tower.find('[data-shows="power-reward"]').textContent = tower.say('eco_tower_map_power_reward', { factor: tower.factorOf(room.powerPercent) });
    tower.find('[data-shows="patrol"]').textContent = tower.say('eco_tower_map_wander_hint', { rooms: type === 'WANDERER' ? patrolled(room, occupied(tower.open())).size : 0 });
    tower.find('[data-shows="collapse"]').textContent = tower.say('eco_tower_map_collapse_hint', { shortest: depthOfExit(tower.open()) ?? 0 });
  }

  Object.assign(tower, { drawFacts, drawTools, drawRoom });
}
