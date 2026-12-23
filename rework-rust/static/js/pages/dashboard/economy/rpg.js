// The page of the game: a bestiary read from a file, the loot that takes the emoji of
// its item, the points of a team, the look of a title, the sums of a dungeon, and the raid.
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const importer = document.querySelector('[data-imports]');
importer?.addEventListener('change', async () => {
  const [file] = importer.files;
  if (!file) return;
  const { imports, question, confirmsLabel, unreadable, lost } = importer.dataset;
  const content = await file.text();
  // The same file can be picked again once it is put right.
  importer.value = '';
  let bestiary;
  try {
    bestiary = JSON.parse(content);
  } catch {
    notices.error(unreadable);
    return;
  }
  if (!await asks(question, { confirmLabel: confirmsLabel, tone: 'warning' })) return;
  importer.disabled = true;
  try {
    const { droppedLoot } = await send(...imports.split(' '), bestiary);
    if (droppedLoot > 0) notices.warning(lost.replace('{count}', droppedLoot));
    location.reload();
  } catch ({ reason }) {
    importer.disabled = false;
    notices.error(typeof reason === 'string' ? reason : document.body.dataset.saveFailed);
  }
});

document.addEventListener('change', ({ target }) => {
  if (!target.matches('[data-item="drops"] [name="itemName"]')) return;
  const { emoji } = target.selectedOptions[0].dataset;
  if (emoji) target.closest('[data-item]').querySelector('[name="emoji"]').value = emoji;
});

// These points are asked once, whatever team earns them.
document.addEventListener('input', ({ target }) => {
  if (!target.matches('[data-alike]')) return;
  for (const field of target.form.elements[target.name]) field.value = target.value;
});

const title = document.querySelector('[data-title-form]');
if (title) {
  const { name, color } = title.elements;
  const count = title.querySelector('[data-name-count]');
  const preview = title.querySelector('[data-title-preview]');
  const show = () => {
    count.textContent = count.dataset.nameCount.replace('{count}', name.value.length);
    preview.textContent = name.value || preview.dataset.unnamed;
    preview.style.color = color.value;
  };
  title.addEventListener('input', show);
  show();
}

const written = (value) => value.toLocaleString(document.documentElement.lang);
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole);

const dungeon = document.querySelector('[data-dungeon-form]');
if (dungeon) {
  const { completionXp, completionCoins } = dungeon.elements;
  const count = dungeon.querySelector('[data-floor-count]');
  const totals = dungeon.querySelector('[data-dungeon-totals]');
  const show = () => {
    const floors = [...dungeon.querySelectorAll('[data-row] select')];
    const bosses = floors.filter(({ value }) => value).map((floor) => floor.selectedOptions[0].dataset);
    const sum = (what, chest = 0) => written(bosses.reduce((total, boss) => total + Number(boss[what]), Number(chest)));
    count.textContent = filled(count.dataset.floorCount, { count: floors.length });
    totals.hidden = bosses.length === 0;
    totals.textContent = filled(totals.dataset.dungeonTotals, {
      health: sum('health'),
      level: written(Math.max(0, ...bosses.map(({ level }) => Number(level)))),
      xp: sum('xp', completionXp.value),
      coins: sum('coins', completionCoins.value),
    });
  };
  dungeon.addEventListener('input', show);
  show();
}

// The spells are cast in this order: the last one picked goes after the others.
document.querySelector('[data-spells]')?.addEventListener('change', ({ target, currentTarget }) => {
  const picked = [...currentTarget.querySelectorAll(':checked')].filter((spell) => spell !== target);
  const last = picked.at(-1)?.closest('label');
  if (last) last.after(target.closest('label'));
  else currentTarget.prepend(target.closest('label'));
  target.focus();
});

const raid = document.querySelector('[data-raid-form]');
if (raid) {
  const { raidHealthFloor, raidHealthCap, raidHealthPerMember } = raid.elements;
  const preview = raid.querySelector('[data-health-preview]');
  const start = raid.querySelector('[data-raid-start]');
  const hint = raid.querySelector('[data-unsaved]');
  const usualHint = hint.textContent;
  const canStart = !start.disabled;
  const content = () => new URLSearchParams(new FormData(raid)).toString();
  const opened = content();
  const show = () => {
    const floor = Number(raidHealthFloor.value);
    const cap = Math.max(floor, Number(raidHealthCap.value));
    const health = (members) => written(Math.min(cap, Math.max(floor, members * Number(raidHealthPerMember.value))));
    preview.textContent = filled(preview.dataset.healthPreview, { small: health(3), large: health(20) });
    // It starts with what is saved, not with what the form holds.
    const isEdited = content() !== opened;
    start.disabled = !canStart || isEdited;
    hint.textContent = canStart && isEdited ? hint.dataset.unsaved : usualHint;
  };
  // Once `dependent_fields.js` turned the parts on or off.
  for (const type of ['input', 'change']) raid.addEventListener(type, () => setTimeout(show));
  show();
}
