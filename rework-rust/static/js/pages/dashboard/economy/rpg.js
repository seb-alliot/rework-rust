// The page of the game: a bestiary read from a file, the loot that takes the emoji of
// its item, the points of a team, the look of a title, the sums of a dungeon, and the
// raid. Its tabs and its forms are drawn again in place: each is dressed as it comes.
import { asks, notices } from 'kotbo/notices';

document.addEventListener('change', async ({ target }) => {
  if (!target.matches('[data-imports]')) return;
  const [file] = target.files;
  if (!file) return;
  const { question, confirmsLabel, unreadable } = target.dataset;
  // The same file can be picked again once it is put right.
  const forget = () => { target.value = ''; };
  try {
    JSON.parse(await file.text());
  } catch {
    notices.error(unreadable);
    forget();
    return;
  }
  if (!await asks(question, { confirmLabel: confirmsLabel, tone: 'warning' })) forget();
  else if (target.isConnected) target.form.requestSubmit();
});
document.addEventListener('htmx:afterRequest', ({ target }) => {
  if (target.id === 'bestiary-file') target.reset();
});

document.addEventListener('change', ({ target }) => {
  if (!target.matches('.rpg-row--loot select')) return;
  const { emoji } = target.selectedOptions[0].dataset;
  if (emoji) target.closest('[data-row]').querySelector('[name$="_emoji"]').value = emoji;
});

// These points are asked once, whatever team earns them.
document.addEventListener('input', ({ target }) => {
  if (!target.matches('[data-alike]')) return;
  for (const field of target.form.elements[target.name]) field.value = target.value;
});

// The spells are cast in this order: the last one picked goes after the others.
document.addEventListener('change', ({ target }) => {
  const spells = target.closest('[data-spells]');
  if (!spells) return;
  const picked = [...spells.querySelectorAll(':checked')].filter((spell) => spell !== target);
  const last = picked.at(-1)?.closest('label');
  if (last) last.after(target.closest('label'));
  else spells.prepend(target.closest('label'));
  target.focus();
});

const written = (value) => value.toLocaleString(document.documentElement.lang);
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole);

function dressTitle(title) {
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

function dressDungeon(dungeon) {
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
  // A floor the server drew comes without an `input`.
  for (const type of ['input', 'kotbo:added']) dungeon.addEventListener(type, show);
  show();
}

function dressRaid(raid) {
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

const DRESSES = { 'title-form': dressTitle, 'dungeon-form': dressDungeon, 'raid-form': dressRaid };
const dressed = new WeakSet();
function dress() {
  for (const [id, dressOne] of Object.entries(DRESSES)) {
    const form = document.getElementById(id);
    if (!form || dressed.has(form)) continue;
    dressed.add(form);
    dressOne(form);
  }
}
dress();
document.addEventListener('kotbo:added', dress);
