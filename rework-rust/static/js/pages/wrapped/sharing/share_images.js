// The pictures of a Wrapped to share: drawn by the server when it is public,
// else here on a canvas.
import { FLAT, INK, drawHoloFlat, drawLogo, drawPearl } from 'kotbo/wrapped-art';
import { isCustomEmoji } from 'kotbo/wrapped-texts';

const MEMBER_IMAGE = new Set(['messages', 'voice', 'streak', 'peak', 'favoriteChannel', 'markdown', 'emojis', 'levels', 'roles', 'eventsGiveaways', 'rpg', 'personality']);

const SERVER_IMAGE = new Set(['intro', 'activity', 'recordDay', 'eventsGiveaways', 'rpg', 'reactions', 'markdown', 'climate', 'staffSummary']);

/** Whether the server draws the slide. */
const hasImage = (kind, slide) => {
  if (kind === 'member') return MEMBER_IMAGE.has(slide.id);
  if (!SERVER_IMAGE.has(slide.id)) return false;
  return slide.id !== 'climate' || (slide.data)?.pulseAverage != null;
};

/** The number the server gives to the slide `slideId`; `null` without a picture. */
export function shareSlideIndex(kind, snapshot, slideId) {
  if ((kind !== 'member' && kind !== 'server') || !snapshot || !('slides' in snapshot)) return null;
  const slides = snapshot.slides;
  const own = slides.find((slide) => slide.id === slideId);
  if (!own || !hasImage(kind, own)) return null;
  return slides.filter((slide) => hasImage(kind, slide)).findIndex((slide) => slide.id === slideId);
}

/** `source`: the `token` of a member's link or the `guildId` of a public server. */
function shareImageUrl(source, file) {
  const root = source.token ? `/api/og/wrapped/${encodeURIComponent(source.token)}` : `/api/og/wrapped/server/${encodeURIComponent(source.guildId)}`;
  return `${root}/slide/${file}.png`;
}

/** The picture drawn by the server, `null` when it gives none. */
export async function serverImage(source, file) {
  if (!source) return null;
  try {
    const response = await fetch(shareImageUrl(source, file), { signal: AbortSignal.timeout(15_000) });
    const blob = response.ok ? await response.blob() : null;
    return blob?.type.includes('png') && blob.size > 0 ? blob : null;
  } catch {
    return null;
  }
}

const LAYOUT_SIZE = {
  portrait: { w: 1080, h: 1920 },
  wide: { w: 1920, h: 1080 },
  list: { w: 1080, h: 1080 },
};

const W = 1080;
const H = 1920;
const FONT = '"SN Pro", Inter, system-ui, sans-serif';

function wrap(ctx, text, maxWidth) {
  const lines = [];
  let line = '';
  for (const word of text.split(/\s+/)) {
    const test = line ? `${line} ${word}` : word;
    if (line && ctx.measureText(test).width > maxWidth) { lines.push(line); line = word; } else line = test;
  }
  if (line) lines.push(line);
  return lines;
}

function fit(ctx, text, weight, start, maxWidth, min = 60) {
  let size = start;
  ctx.font = `${weight} ${size}px ${FONT}`;
  while (size > min && ctx.measureText(text).width > maxWidth) { size -= 6; ctx.font = `${weight} ${size}px ${FONT}`; }
  return size;
}

const TILES = ['violet', 'blue', 'orange', 'green', 'rose', 'cyan'];

function drawText(ctx, value, x, y, weight, size, maxWidth, color) {
  fit(ctx, value, weight, size, maxWidth, 24);
  ctx.fillStyle = color;
  ctx.fillText(value, x, y, maxWidth);
}

const BG = '#0b0a14';

function dark(ctx, w, h) {
  ctx.fillStyle = BG;
  ctx.fillRect(0, 0, w, h);
}

function drawRecap(ctx, spec) {
  dark(ctx, W, H);
  drawPearl(ctx, 60, 60, 960, 700, 64);
  drawLogo(ctx, Path2D, (W - 459) / 2, 130, 360);
  ctx.textAlign = 'center';
  drawText(ctx, spec.hero, W / 2, 600, 900, 96, 860, INK);
  drawText(ctx, spec.kicker, W / 2, 690, 600, 42, 860, INK);
  ctx.textAlign = 'left';
  spec.lines.slice(0, 6).forEach(([label, value], i) => {
    const x = 60 + (i % 2) * 492;
    const y = 792 + Math.floor(i / 2) * 340;
    drawHoloFlat(ctx, FLAT[TILES[i]], x, y, 468, 316, 48);
    drawText(ctx, label, x + 40, y + 80, 700, 38, 388, '#fff');
    drawText(ctx, value, x + 40, y + 260, 900, 120, 388, '#fff');
  });
}

function drawWide(ctx, spec) {
  const w = 1920;
  dark(ctx, w, 1080);
  drawPearl(ctx, 60, 60, 660, 960, 64);
  drawLogo(ctx, Path2D, 60 + (660 - 459) / 2, 150, 360);
  ctx.textAlign = 'center';
  drawText(ctx, spec.hero, 390, 700, 900, 84, 580, INK);
  drawText(ctx, spec.kicker, 390, 780, 600, 40, 580, INK);
  drawText(ctx, spec.footer, 390, 960, 600, 32, 580, INK);
  ctx.textAlign = 'left';
  spec.lines.slice(0, 6).forEach(([label, value], i) => {
    const x = 760 + (i % 3) * 384;
    const y = 60 + Math.floor(i / 3) * 492;
    drawHoloFlat(ctx, FLAT[TILES[i]], x, y, 360, 468, 48);
    drawText(ctx, label, x + 36, y + 80, 700, 36, 290, '#fff');
    drawText(ctx, value, x + 36, y + 400, 900, 120, 290, '#fff');
  });
}

function drawList(ctx, spec) {
  const s = 1080;
  dark(ctx, s, s);
  drawHoloFlat(ctx, FLAT[spec.accent], 0, 0, s, s, 0);
  drawLogo(ctx, Path2D, 80, 70, 150);
  ctx.textAlign = 'right';
  drawText(ctx, spec.kicker, s - 80, 130, 700, 36, 640, '#fff');
  ctx.textAlign = 'left';
  drawText(ctx, spec.hero, 80, 330, 900, 120, 920, '#fff');
  const rows = spec.lines.slice(0, 6);
  const rowH = Math.min(112, (s - 400 - 140) / Math.max(rows.length, 1));
  rows.forEach(([label, value], i) => {
    const y = 390 + i * (rowH + 14);
    ctx.beginPath();
    ctx.roundRect(80, y, s - 160, rowH, 32);
    ctx.fillStyle = 'rgba(255,255,255,0.16)';
    ctx.fill();
    drawText(ctx, label, 120, y + rowH * 0.62, 600, 38, 480, '#fff');
    ctx.textAlign = 'right';
    drawText(ctx, value, s - 120, y + rowH * 0.64, 900, 56, 360, '#fff');
    ctx.textAlign = 'left';
  });
  drawText(ctx, spec.footer, 80, s - 50, 600, 30, 900, 'rgba(255,255,255,0.8)');
}

function drawStory(ctx, spec) {
  const pad = 96;
  const inner = W - pad * 2;
  drawHoloFlat(ctx, FLAT[spec.accent], 0, 0, W, H, 0);

  ctx.font = `900 760px ${FONT}`;
  ctx.fillStyle = 'rgba(255,255,255,0.14)';
  ctx.fillText('26', W - ctx.measureText('26').width * 0.9, 420);
  drawLogo(ctx, Path2D, pad, 110, 200);
  drawText(ctx, spec.kicker, pad, 440, 700, 42, inner, '#fff');
  let y = 580;
  ctx.font = `700 70px ${FONT}`;
  for (const text of spec.lead) for (const line of wrap(ctx, text, inner)) { ctx.fillText(line, pad, y); y += 84; }
  y += 40;
  const size = fit(ctx, spec.hero, 900, 320, inner);
  if (ctx.measureText(spec.hero).width > inner * 0.98) {
    ctx.font = `900 ${Math.round(size * 0.66)}px ${FONT}`;
    for (const line of wrap(ctx, spec.hero, inner)) { y += Math.round(size * 0.7); ctx.fillText(line, pad, y); }
  } else { y += size * 0.85; ctx.fillText(spec.hero, pad, y); }
  y += 130;
  for (const [label, value] of spec.lines) {
    if (y > H - 220) break;
    ctx.font = `800 52px ${FONT}`;
    ctx.fillStyle = '#fff';
    ctx.fillText(value, W - pad - ctx.measureText(value).width, y);
    drawText(ctx, label, pad, y, 500, 40, inner - 300, '#fff');
    ctx.fillStyle = 'rgba(255,255,255,0.28)';
    ctx.fillRect(pad, y + 28, inner, 2);
    y += 98;
  }
  drawText(ctx, spec.footer, pad, H - 100, 700, 38, inner, '#fff');
}

export async function renderCard(spec) {
  const layout = spec.layout ?? 'portrait';
  const size = LAYOUT_SIZE[layout];
  const canvas = document.createElement('canvas');
  canvas.width = size.w;
  canvas.height = size.h;
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('canvas');
  ctx.textBaseline = 'alphabetic';
  if (!spec.recap) drawStory(ctx, spec);
  else if (layout === 'wide') drawWide(ctx, spec);
  else if (layout === 'list') drawList(ctx, spec);
  else drawRecap(ctx, spec);
  return new Promise((resolve, reject) => canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error('png'))), 'image/png'));
}

export function downloadBlob(blob, filename) {
  const url = URL.createObjectURL(blob);

  if (!('download' in HTMLAnchorElement.prototype)) {
    window.open(url, '_blank', 'noopener');
    setTimeout(() => URL.revokeObjectURL(url), 60_000);
    return;
  }
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
}

/** The picture of the recap, shaped like `layout`. */
export async function recapBlob(source, card, layout = 'portrait') {
  const remote = layout === 'portrait' ? await serverImage(source, 'recap') : null;
  if (remote) return remote;
  const lines = card.tiles.filter((tile) => tile.value && !isCustomEmoji(tile.value)).slice(0, layout === 'list' ? 6 : 8).map((tile) => [tile.label, tile.value]);
  return renderCard({ accent: 'violet', recap: true, layout, kicker: card.kicker, lead: [card.title], hero: card.hero, lines, footer: 'Kotbo Wrapped 2026' });
}

/** What a slide says, to draw it. */
export function readSlideText(root) {
  const text = (el) => (el.textContent ?? '').replace(/\s+/g, ' ').trim();
  if (!root) return { lead: [], hero: '', lines: [] };
  const lead = [...root.querySelectorAll('.lead')].map(text).filter(Boolean).slice(0, 3);
  const hero = [...root.querySelectorAll('.hero')].map(text).filter(Boolean).slice(0, 1).join(' ');
  const lines = [...root.querySelectorAll('.foot > span')].map((el) => {
    const value = el.querySelector('b');
    return [text(el).replace(text(value ?? el), '').trim(), value ? text(value) : ''];
  }).filter(([, v]) => v);
  return { lead, hero, lines };
}
