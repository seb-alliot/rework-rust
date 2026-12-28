// A floor or a whole tower read from a file.
import { asks } from 'kotbo/notices';
import { read } from 'kotbo/tower-floors';

export function addFiles(tower) {
  // The files.

  function complain(place, message = '') {
    const line = tower.find(`[data-shows="${place}"]`);
    line.textContent = message;
    line.hidden = !message;
  }

  async function importFloor(file) {
    complain('floor-file');
    try {
      const raw = JSON.parse(await file.text());
      const floor = read(raw, tower.limits);
      const { name, variant, weight } = tower.open();
      tower.change({ ...floor, name: typeof raw.name === 'string' ? floor.name : name, variant, weight });
    } catch {
      complain('floor-file', tower.say('eco_tower_map_import_invalid'));
    }
  }

  async function importTower(file) {
    complain('tower-file');
    const unreadable = tower.say('eco_tower_import_all_invalid', { max: tower.mostFloors });
    let raw;
    try {
      raw = JSON.parse(await file.text());
    } catch {
      return complain('tower-file', unreadable);
    }
    const cards = Array.isArray(raw) ? raw : raw?.floors;
    if (!Array.isArray(cards) || !cards.length || cards.length > tower.mostFloors) return complain('tower-file', unreadable);
    const next = [];
    for (const card of cards) {
      try {
        next.push(read(card, tower.limits));
      } catch {
        return complain('tower-file', tower.say('eco_tower_import_all_invalid_card', { card: next.length + 1 }));
      }
    }
    const question = [tower.say('eco_tower_import_all_confirm', { cards: next.length }), tower.say('eco_tower_import_all_confirm_desc', { current: tower.floors.length })];
    if (await asks(question.join('\n'), { confirmLabel: tower.say('eco_tower_import_all_confirm_button'), tone: 'danger' })) tower.show(next, 0);
  }

  Object.assign(tower, { importFloor, importTower });
}
