// The settings of the open floor and of the picked room, as they are changed.
import { OFFERS, cellsOf, within } from 'kotbo/tower-floors';

export function addSettings(tower) {
  const numberIn = (field) => within(Math.trunc(field.valueAsNumber) || Number(field.dataset.usual), { min: Number(field.min), max: Number(field.max) });

  function changeFloor(field) {
    const { floor: setting } = field.dataset;
    const value = field.type === 'checkbox' ? field.checked : field.type === 'number' ? numberIn(field) : field.value;
    if (setting !== 'width' && setting !== 'height') return tower.change({ [setting]: value });
    const { width, height } = { ...tower.open(), [setting]: value };
    // What no longer fits is gone.
    tower.change({ width, height, rooms: tower.open().rooms.filter((room) => cellsOf(room).every(([x, y]) => x < width && y < height)) });
  }

  function changeSetting(field) {
    const { room: setting } = field.dataset;
    const room = tower.picked();
    if (!room) return;
    if (setting === 'traits' || setting === 'offers') {
      const values = tower.all(`[data-room="${setting}"]:checked`).map(({ value }) => value);
      return tower.changeRoom({ [setting]: setting === 'offers' ? OFFERS.filter((offer) => values.includes(offer)) : values });
    }
    if (field.type === 'checkbox') return tower.changeRoom({ [setting]: field.checked });
    if (field.type === 'number') return tower.changeRoom({ [setting]: numberIn(field) });
    tower.changeRoom({ [setting]: 'number' in field.dataset ? Number(field.value) : field.value || null });
  }

  tower.editor.addEventListener('change', ({ target }) => {
    if (target.type === 'file') {
      const [file] = target.files;
      const take = target.dataset.reads === 'tower' ? tower.importTower : tower.importFloor;
      if (file) take(file);
      // The same file can be picked again once it is put right.
      target.value = '';
    } else if (target.dataset.floor) changeFloor(target);
    else if (target.dataset.room) changeSetting(target);
  });
}
