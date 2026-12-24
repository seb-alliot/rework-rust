// `components/studio/icon_picker.html`. The file of the icons is asked for once by page:
// a name, and what its SVG holds.
import { isFlat } from 'kotbo/studio-role-icon-drawing';

const PAGE_SIZE = 48;
/* The most useful ones, shown before anything is looked for. */
const POPULAR = [
  'crown', 'trophy', 'star', 'gem', 'swords', 'shield', 'shield-check', 'rocket', 'flame', 'lightbulb', 'gamepad-2', 'skull',
  'ghost', 'music', 'heart', 'zap', 'sun', 'moon', 'mic', 'headphones', 'bell', 'settings', 'bot', 'users',
  'globe', 'compass', 'sparkles', 'gift', 'hammer', 'wrench', 'medal', 'award', 'target', 'puzzle', 'castle', 'wand-sparkles',
  'megaphone', 'video', 'palette', 'brush', 'code', 'terminal', 'server', 'lock', 'key', 'bomb', 'axe', 'anchor',
  'cat', 'dog', 'paw-print', 'bird', 'fish', 'leaf', 'flower-2', 'snowflake', 'coffee', 'pizza', 'cake', 'flag',
];
/* What the names of each category hold. */
const CATEGORIES = {
  illustrated: ['disco-'],
  gaming: ['sword', 'shield', 'gamepad', 'trophy', 'crown', 'skull', 'ghost', 'dice', 'puzzle', 'target', 'axe', 'bomb', 'wand', 'castle', 'medal', 'flame'],
  discord: ['hash', 'message', 'mic', 'headphones', 'volume', 'bot', 'at-sign', 'users', 'user', 'bell', 'megaphone', 'video'],
  nature: ['leaf', 'tree', 'flower', 'sun', 'moon', 'cloud', 'snowflake', 'mountain', 'waves', 'droplet', 'wind', 'sprout', 'star'],
  animal: ['cat', 'dog', 'bird', 'fish', 'rabbit', 'turtle', 'bug', 'squirrel', 'rat', 'snail', 'worm', 'panda', 'bone', 'paw'],
  food: ['pizza', 'coffee', 'cake', 'cookie', 'apple', 'beer', 'wine', 'burger', 'egg', 'cherry', 'citrus', 'ice-cream', 'soup', 'sandwich'],
  tech: ['code', 'terminal', 'cpu', 'server', 'database', 'wifi', 'monitor', 'smartphone', 'laptop', 'git', 'binary', 'bug', 'cloud', 'keyboard'],
  design: ['palette', 'brush', 'pen', 'pencil', 'image', 'layers', 'shapes', 'scissors', 'ruler', 'pipette', 'sparkles', 'frame'],
  sport: ['dumbbell', 'bike', 'football', 'goal', 'medal', 'trophy', 'volleyball', 'swimming', 'timer', 'flag'],
  sign: ['check', 'x', 'alert', 'info', 'help', 'ban', 'lock', 'key', 'shield', 'heart', 'star', 'zap', 'arrow', 'plus', 'minus'],
  shape: ['circle', 'square', 'triangle', 'hexagon', 'octagon', 'pentagon', 'diamond', 'heart', 'star', 'cross'],
};

let asked;
/** `{ name: drawing }`. */
export function readIcons(address) {
  asked ??= fetch(address).then((response) => {
    if (!response.ok) throw new Error(`${address}: ${response.status}`);
    return response.json();
  });
  return asked;
}

/** `picked`: gives the name of the one marked. Gives back what draws it all again. */
export function startPicker(root, icons, picked) {
  const names = Object.keys(icons);
  const part = (name) => root.querySelector(`[data-${name}]`);
  const [search, grid, pages, said] = ['search', 'grid', 'pages', 'said'].map(part);
  const model = part('tile').content.firstElementChild;
  let category = 'popular';
  let page = 0;

  function found() {
    const looked = search.value.trim().toLowerCase();
    // A name is looked for in all of them, even from the popular ones.
    if (category === 'popular' && !looked) return POPULAR.filter((name) => icons[name]);
    const words = CATEGORIES[category];
    return names.filter((name) => name.includes(looked) && (!words || words.some((word) => name.includes(word))));
  }

  function tileOf(name) {
    const tile = model.cloneNode(true);
    const drawing = tile.firstElementChild;
    tile.title = name;
    tile.ariaLabel = name;
    tile.dataset.icon = name;
    tile.setAttribute('aria-pressed', name === picked());
    drawing.setAttribute('fill', isFlat(name) ? 'currentColor' : 'none');
    drawing.setAttribute('stroke', isFlat(name) ? 'none' : 'currentColor');
    drawing.innerHTML = icons[name];
    return tile;
  }

  function show() {
    const all = found();
    const count = Math.max(1, Math.ceil(all.length / PAGE_SIZE));
    grid.replaceChildren(...all.slice(page * PAGE_SIZE, (page + 1) * PAGE_SIZE).map(tileOf));
    part('none').hidden = all.length > 0;
    pages.hidden = count < 2;
    said.textContent = said.dataset.said.replace('{page}', page + 1).replace('{pages}', count).replace('{count}', all.length);
    pages.querySelector('[data-turns="-1"]').disabled = page === 0;
    pages.querySelector('[data-turns="1"]').disabled = page >= count - 1;
  }

  const mark = () => {
    for (const tile of grid.children) tile.setAttribute('aria-pressed', tile.dataset.icon === picked());
  };

  search.addEventListener('input', () => {
    page = 0;
    show();
  });
  root.addEventListener('click', ({ target }) => {
    const chosen = target.closest('[data-category]');
    const turn = target.closest('[data-turns]');
    const tile = target.closest('[data-icon]');
    if (chosen) {
      category = chosen.dataset.category;
      page = 0;
      for (const other of root.querySelectorAll('[data-category]')) other.setAttribute('aria-pressed', other === chosen);
      show();
    } else if (turn) {
      page += Number(turn.dataset.turns);
      show();
    } else if (tile) {
      root.dispatchEvent(new CustomEvent('studio:icon', { bubbles: true, detail: tile.dataset.icon }));
      mark();
    }
  });
  part('loading').hidden = true;
  show();
  return mark;
}
