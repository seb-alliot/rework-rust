// The cards of arrival, departure and boost: one drawing, painted here for its previews
// as the bot paints the one it sends (`packages/shared/src/welcomeCard.ts`).

export const WIDTH = 800;
export const HEIGHT = 300;

const DARK = { title: '#ffffff', name: '#57f287', subtitle: '#b8bcc8' };

/** The colors of a card on this background; its texts follow how bright it is. */
export function paletteOf(background, color) {
  if (background === 'LIGHT') {
    return { from: '#f4f5f7', to: '#e5e7eb', title: '#111827', name: '#047857', subtitle: '#4b5563', border: '#5865f259', glow: '#5865f214' };
  }
  if (background === 'DARK') return { from: '#0b0e14', to: '#0b0e14', ...DARK, border: '#ffffff1f', glow: '#00000000' };
  if (background === 'CUSTOM' && color) {
    const [red, green, blue] = [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16));
    const isLight = (0.299 * red + 0.587 * green + 0.114 * blue) / 255 > 0.6;
    return isLight
      ? { from: color, to: color, title: '#111827', name: '#065f46', subtitle: '#374151', border: '#00000033', glow: '#00000000' }
      : { from: color, to: color, ...DARK, border: '#ffffff33', glow: '#00000000' };
  }
  return { from: '#0b0e14', to: '#161a29', ...DARK, border: '#5865f24d', glow: '#5865f226' };
}

/** The card of a server that drew none. */
export function usualDesign(palette = paletteOf('KOTBO')) {
  const text = (id, y, size, color, bold, text, upper = false) => ({ id, type: 'text', x: 400, y, size, color, bold, upper, text });
  return {
    background: { from: palette.from, to: palette.to },
    imageOpacity: 50,
    border: palette.border,
    glow: palette.glow,
    elements: [
      { id: 'avatar', type: 'avatar', x: 400, y: 85, size: 110, radius: 50, ring: '#5865f2', ringWidth: 3 },
      text('title', 195, 36, palette.title, true, '{title}'),
      text('name', 230, 24, palette.name, true, '{username}', true),
      text('subtitle', 265, 14, palette.subtitle, false, '{subtitle}'),
    ],
  };
}

function roundedPath(context, x, y, width, height, corner) {
  const radius = Math.min(corner, width / 2, height / 2);
  context.beginPath();
  context.moveTo(x + radius, y);
  context.lineTo(x + width - radius, y);
  context.quadraticCurveTo(x + width, y, x + width, y + radius);
  context.lineTo(x + width, y + height - radius);
  context.quadraticCurveTo(x + width, y + height, x + width - radius, y + height);
  context.lineTo(x + radius, y + height);
  context.quadraticCurveTo(x, y + height, x, y + height - radius);
  context.lineTo(x, y + radius);
  context.quadraticCurveTo(x, y, x + radius, y);
  context.closePath();
}

/** A circle at 50 %, a rounded square under it. */
function avatarPath(context, { x, y, size, radius }, grown) {
  const side = size + grown * 2;
  if (radius < 50) {
    roundedPath(context, x - side / 2, y - side / 2, side, side, (side * radius) / 100);
    return;
  }
  context.beginPath();
  context.arc(x, y, side / 2, 0, Math.PI * 2);
  context.closePath();
}

function paintAvatar(context, element, image) {
  const { x, y, size, ring, ringWidth } = element;
  context.save();
  avatarPath(context, element, 0);
  if (image) {
    context.clip();
    context.drawImage(image, x - size / 2, y - size / 2, size, size);
  } else {
    context.fillStyle = '#5865f2';
    context.fill();
  }
  context.restore();
  if (ringWidth <= 0) return;
  avatarPath(context, element, 1);
  context.strokeStyle = ring;
  context.lineWidth = ringWidth;
  context.stroke();
}

function paintText(context, { x, y, size, color, bold, upper, text }, said) {
  const value = said(text);
  context.textAlign = 'center';
  context.textBaseline = 'alphabetic';
  context.fillStyle = color;
  context.font = `${bold ? 'bold ' : ''}${size}px "DejaVu Sans", Arial, sans-serif`;
  context.fillText(upper ? value.toUpperCase() : value, x, y);
}

function paintBackground(context, design, image) {
  const gradient = context.createLinearGradient(0, 0, WIDTH, HEIGHT);
  gradient.addColorStop(0, design.background.from);
  gradient.addColorStop(1, design.background.to);
  roundedPath(context, 0, 0, WIDTH, HEIGHT, 16);
  context.fillStyle = gradient;
  context.fill();
  if (image && design.imageOpacity > 0) {
    context.save();
    roundedPath(context, 0, 0, WIDTH, HEIGHT, 16);
    context.clip();
    const scale = Math.max(WIDTH / image.width, HEIGHT / image.height);
    const [width, height] = [image.width * scale, image.height * scale];
    context.globalAlpha = design.imageOpacity / 100;
    context.drawImage(image, (WIDTH - width) / 2, (HEIGHT - height) / 2, width, height);
    context.restore();
  }
  context.strokeStyle = design.border;
  context.lineWidth = 2;
  context.strokeRect(1, 1, WIDTH - 2, HEIGHT - 2);
  const glow = context.createRadialGradient(WIDTH / 2, HEIGHT / 2, 0, WIDTH / 2, HEIGHT / 2, 350);
  glow.addColorStop(0, design.glow);
  glow.addColorStop(1, '#00000000');
  context.fillStyle = glow;
  context.fillRect(0, 0, WIDTH, HEIGHT);
}

/** `said` writes a text of the card, its words replaced. */
function paint(canvas, design, { avatar, background, said }) {
  const context = canvas.getContext('2d');
  context.clearRect(0, 0, WIDTH, HEIGHT);
  paintBackground(context, design, background);
  // One over the other, in the order of the list.
  for (const element of design.elements) {
    if (element.type === 'avatar') paintAvatar(context, element, avatar);
    else if (element.type === 'text') paintText(context, element, said);
    else {
      const { x, y, width, height, radius, color } = element;
      roundedPath(context, x - width / 2, y - height / 2, width, height, radius);
      context.fillStyle = color;
      context.fill();
    }
  }
}

// The images by their address: one not loaded yet, or that can't be, isn't painted. Never
// read back from the canvas, which most hosts would refuse.
const images = new Map();
function imageAt(address) {
  if (images.has(address)) return images.get(address);
  images.set(address, null);
  const image = new Image();
  image.addEventListener('load', () => {
    images.set(address, image);
    for (const canvas of document.querySelectorAll('canvas.welcome-card')) paintCard(canvas, canvas.closest('form'));
  });
  image.src = address;
  return null;
}

/** The preview of the message in `form`, which says how its card is made. */
const cardIn = (form) => form.querySelector('[data-message-preview]').dataset;

/** The drawing `form` holds, or the usual one of its card. */
export function designIn(form) {
  const { kind, design } = cardIn(form);
  const drawn = form.elements[design].value;
  if (drawn) return JSON.parse(drawn);
  if (kind !== 'welcome') return usualDesign();
  return usualDesign(paletteOf(form.elements.welcomeCardBackground?.value, form.elements.welcomeCardColor?.value));
}

/** The other names the bot gives to the words of an example. */
const ALIASES = {
  user: 'username', utilisateur: 'username', pseudo: 'username', displayName: 'username', nom: 'username',
  serveur: 'server', membres: 'memberCount', members: 'memberCount', 'server.human_count': 'memberCount', boosts: 'boostCount',
};

/** Paints the card of `form` in `canvas`, again once its images are there. */
export function paintCard(canvas, form) {
  const { cardTitle, cardSubtitle, image, words } = cardIn(form);
  const values = { ...Object.fromEntries(JSON.parse(words)), title: cardTitle, subtitle: cardSubtitle };
  const address = form.elements[image].value.trim();
  paint(canvas, designIn(form), {
    avatar: imageAt('/favicon.svg'),
    background: /^https?:\/\//.test(address) ? imageAt(address) : null,
    said: (text) => text.replace(/\{([\w.]+)\}/g, (whole, word) => values[ALIASES[word] ?? word] ?? whole),
  });
}
