// What is drawn in a Wrapped: the logo and its sticker, the flat colors of the
// shared pictures, and the scene of each archetype.
import { isCalm } from 'kotbo/wrapped-texts';

const LOGO_NUMBER = 'M37.3 64.5L14.8 64.5Q15.4 56.4 20.2 50.5Q25.1 44.7 33.1 41.5Q41.2 38.4 51.2 38.4L51.2 38.4Q60.8 38.4 67.9 41.3Q75.1 44.1 79.0 49.2Q83.0 54.3 83.0 60.9L83.0 60.9Q83.0 66.1 80.0 70.6Q77.0 75.1 70.8 79.2Q64.7 83.4 55.0 87.4L55.0 87.4L39.4 93.9L39.2 88.4L84.6 88.4L84.6 106L16.7 106L16.7 90.5L45.2 75.3Q51.4 72.0 54.6 69.9Q57.9 67.8 59.2 66.1Q60.4 64.4 60.4 62.4L60.4 62.4Q60.4 60.2 59.3 58.7Q58.1 57.2 55.8 56.3Q53.5 55.5 50.3 55.5L50.3 55.5Q45.9 55.5 43.2 56.7Q40.4 58.0 39.0 60.0Q37.6 62 37.3 64.5L37.3 64.5ZM121.8 38.4L121.8 38.4Q130.9 38.4 137.9 41.2Q144.9 44.0 149.1 48.6Q153.4 53.3 154.2 59.1L154.2 59.1L133.7 59.1Q132.6 57.0 129.8 55.6Q127.1 54.3 122.4 54.3L122.4 54.3Q116.9 54.3 113.2 56.3Q109.4 58.3 107.5 62.2Q105.6 66.1 105.6 72.0L105.6 72.0Q105.6 78.7 107.7 83.0Q109.7 87.3 113.5 89.5Q117.2 91.6 122.5 91.6L122.5 91.6Q125.9 91.6 128.2 90.7Q130.4 89.8 131.6 88.3Q132.8 86.8 132.8 85.1L132.8 85.1Q132.8 82.9 131.6 81.5Q130.4 80.0 128.2 79.3Q126.0 78.6 122.7 78.6L122.7 78.6Q118.4 78.6 114.2 80.3Q110.0 81.9 105.9 85.9L105.9 85.9L98.9 81.4Q101.5 75.8 105.6 71.6Q109.7 67.5 115.4 65.1Q121.2 62.7 128.7 62.7L128.7 62.7Q137.1 62.7 143.1 65.5Q149.1 68.2 152.3 73.1Q155.5 78.0 155.5 84.3L155.5 84.3Q155.5 91.0 151.7 96.2Q147.9 101.5 140.5 104.5Q133.1 107.6 122.1 107.6L122.1 107.6Q109.4 107.6 101.1 103.1Q92.9 98.7 88.8 90.9Q84.8 83.1 84.8 73.1L84.8 73.1Q84.8 63.1 88.9 55.2Q93.0 47.4 101.2 42.9Q109.5 38.4 121.8 38.4Z';
const LOGO_WORD = 'M46.0 120.2L48.6 127.5L47.3 127.5L49.6 120.2L54.0 120.2L50.5 130L46.1 130L43.3 122.3L44.6 122.3L41.8 130L37.4 130L34.0 120.2L38.3 120.2L40.6 127.5L39.4 127.5L41.9 120.2L46.0 120.2ZM54.9 123.6L54.3 120.2L58.7 120.2L59.2 123.7L59.2 130L54.9 130L54.9 123.6ZM63.6 120.0L63.6 120.0L63.6 123.7Q63.0 123.6 62.5 123.5Q62.1 123.5 61.7 123.5L61.7 123.5Q61.1 123.5 60.5 123.7Q59.9 123.9 59.6 124.5Q59.2 125.1 59.2 126.2L59.2 126.2L58.5 125.3Q58.7 124.2 58.9 123.3Q59.2 122.3 59.6 121.6Q60.1 120.8 60.7 120.4Q61.4 119.9 62.4 119.9L62.4 119.9Q62.7 119.9 63.0 119.9Q63.2 120.0 63.6 120.0ZM77.8 130L73.3 130L72.8 126.5L73.3 125.1L72.8 123.7L73.3 120.2L77.8 120.2L77.1 125.1L77.8 130ZM74.2 125.1L74.2 125.1Q74.0 126.7 73.3 127.8Q72.7 129.0 71.6 129.7Q70.5 130.3 69.1 130.3L69.1 130.3Q67.7 130.3 66.6 129.7Q65.5 129.0 64.9 127.8Q64.3 126.7 64.3 125.1L64.3 125.1Q64.3 123.6 64.9 122.4Q65.5 121.2 66.6 120.6Q67.7 119.9 69.1 119.9L69.1 119.9Q70.5 119.9 71.6 120.6Q72.7 121.2 73.3 122.4Q74.0 123.5 74.2 125.1ZM68.7 125.1L68.7 125.1Q68.7 125.7 68.9 126.1Q69.1 126.5 69.5 126.8Q70.0 127.1 70.5 127.1L70.5 127.1Q71.1 127.1 71.6 126.8Q72.1 126.5 72.5 126.1Q72.9 125.7 73.1 125.1L73.1 125.1Q72.9 124.6 72.5 124.1Q72.1 123.7 71.6 123.4Q71.1 123.2 70.5 123.2L70.5 123.2Q70.0 123.2 69.5 123.4Q69.1 123.7 68.9 124.1Q68.7 124.6 68.7 125.1ZM79.1 132.8L79.1 120.2L83.5 120.2L83.5 122.6L83.3 123.1L83.3 126.3L83.5 127.3L83.5 132.8L79.1 132.8ZM82.2 125.1L82.2 125.1Q82.4 123.5 83.0 122.4Q83.7 121.2 84.8 120.6Q85.9 119.9 87.2 119.9L87.2 119.9Q88.7 119.9 89.8 120.6Q90.8 121.2 91.4 122.4Q92.0 123.6 92.0 125.1L92.0 125.1Q92.0 126.7 91.4 127.8Q90.8 129.0 89.8 129.7Q88.7 130.3 87.2 130.3L87.2 130.3Q85.9 130.3 84.8 129.7Q83.7 129.0 83.0 127.8Q82.4 126.7 82.2 125.1ZM87.7 125.1L87.7 125.1Q87.7 124.6 87.5 124.1Q87.2 123.7 86.8 123.4Q86.4 123.2 85.9 123.2L85.9 123.2Q85.3 123.2 84.8 123.4Q84.2 123.7 83.8 124.1Q83.5 124.6 83.3 125.1L83.3 125.1Q83.5 125.7 83.8 126.1Q84.2 126.5 84.8 126.8Q85.3 127.1 85.9 127.1L85.9 127.1Q86.4 127.1 86.8 126.8Q87.2 126.5 87.5 126.1Q87.7 125.7 87.7 125.1ZM93.3 132.8L93.3 120.2L97.6 120.2L97.6 122.6L97.5 123.1L97.5 126.3L97.6 127.3L97.6 132.8L93.3 132.8ZM96.4 125.1L96.4 125.1Q96.5 123.5 97.2 122.4Q97.9 121.2 99.0 120.6Q100.0 119.9 101.4 119.9L101.4 119.9Q102.9 119.9 103.9 120.6Q105.0 121.2 105.6 122.4Q106.2 123.6 106.2 125.1L106.2 125.1Q106.2 126.7 105.6 127.8Q105.0 129.0 103.9 129.7Q102.9 130.3 101.4 130.3L101.4 130.3Q100.0 130.3 99.0 129.7Q97.9 129.0 97.2 127.8Q96.5 126.7 96.4 125.1ZM101.9 125.1L101.9 125.1Q101.9 124.6 101.6 124.1Q101.4 123.7 101.0 123.4Q100.6 123.2 100.0 123.2L100.0 123.2Q99.5 123.2 98.9 123.4Q98.4 123.7 98.0 124.1Q97.6 124.6 97.5 125.1L97.5 125.1Q97.6 125.7 98.0 126.1Q98.4 126.5 98.9 126.8Q99.5 127.1 100.0 127.1L100.0 127.1Q100.6 127.1 101.0 126.8Q101.4 126.5 101.6 126.1Q101.9 125.7 101.9 125.1ZM113.5 130.3L113.5 130.3Q111.6 130.3 110.2 129.7Q108.8 129.0 107.9 127.8Q107.1 126.6 107.1 125.1L107.1 125.1Q107.1 123.5 107.9 122.4Q108.7 121.2 110.1 120.6Q111.5 119.9 113.2 119.9L113.2 119.9Q115.1 119.9 116.3 120.7Q117.6 121.5 118.3 122.9Q119.0 124.3 119.0 126.2L119.0 126.2L110.6 126.2L110.6 123.9L116.5 123.9L115.3 124.7Q115.2 124.1 115.0 123.7Q114.7 123.3 114.3 123.1Q114.0 122.8 113.4 122.8L113.4 122.8Q112.8 122.8 112.3 123.1Q111.9 123.3 111.7 123.8Q111.5 124.2 111.5 124.7L111.5 124.7Q111.5 125.5 111.8 126.1Q112.2 126.6 112.9 126.9Q113.7 127.2 114.8 127.2L114.8 127.2Q115.9 127.2 116.9 127.0Q117.9 126.7 118.7 126.3L118.7 126.3L118.7 128.9Q117.6 129.6 116.4 129.9Q115.1 130.3 113.5 130.3ZM133.4 130L128.9 130L128.5 126.4L129.1 125.2L128.5 123.5L129.3 116.9L133.8 116.9L132.7 124.8L133.4 130ZM129.8 125.1L129.8 125.1Q129.6 126.7 128.9 127.8Q128.3 129.0 127.2 129.7Q126.1 130.3 124.7 130.3L124.7 130.3Q123.3 130.3 122.2 129.7Q121.1 129.0 120.5 127.8Q119.9 126.7 119.9 125.1L119.9 125.1Q119.9 123.6 120.5 122.4Q121.1 121.2 122.2 120.6Q123.3 119.9 124.7 119.9L124.7 119.9Q126.1 119.9 127.2 120.6Q128.3 121.2 128.9 122.4Q129.6 123.5 129.8 125.1ZM124.3 125.1L124.3 125.1Q124.3 125.7 124.5 126.1Q124.7 126.5 125.1 126.8Q125.5 127.1 126.1 127.1L126.1 127.1Q126.7 127.1 127.2 126.8Q127.7 126.5 128.1 126.1Q128.5 125.7 128.7 125.1L128.7 125.1Q128.5 124.6 128.1 124.1Q127.7 123.7 127.2 123.4Q126.7 123.2 126.1 123.2L126.1 123.2Q125.5 123.2 125.1 123.4Q124.7 123.7 124.5 124.1Q124.3 124.6 124.3 125.1Z';

export const FLAT = {
  violet: '#6d28d9', blue: '#1d4ed8', green: '#047857', rose: '#be123c', orange: '#c2410c', cyan: '#0e7490',
};
export const INK = '#17181c';

export function drawLogo(ctx, Path, x, y, height) {
  const s = height / 138;
  const number = new Path(LOGO_NUMBER);
  ctx.save();
  ctx.translate(x + 3 * s, y - 5 * s);
  ctx.scale(s, s);
  ctx.lineWidth = 2.2;
  for (const [dy, color] of [[-28, '#38bdf8'], [-15, '#a855f7']]) {
    ctx.save();
    ctx.translate(0, dy);
    ctx.strokeStyle = color;
    ctx.stroke(number);
    ctx.restore();
  }
  ctx.lineWidth = 4;
  ctx.strokeStyle = '#ffffff';
  ctx.stroke(number);
  const gradient = ctx.createLinearGradient(15, 38, 155, 108);
  gradient.addColorStop(0, '#ff5ea8');
  gradient.addColorStop(0.55, '#a855f7');
  gradient.addColorStop(1, '#38bdf8');
  ctx.fillStyle = gradient;
  ctx.fill(number);

  ctx.fillStyle = INK;
  ctx.beginPath();
  ctx.roundRect(18, 109, 132, 30, 15);
  ctx.fill();
  ctx.fillStyle = '#ffffff';
  ctx.fill(new Path(LOGO_WORD));

  ctx.beginPath();
  ctx.arc(151, 44, 20, 0, Math.PI * 2);
  ctx.fillStyle = INK;
  ctx.fill();
  ctx.lineWidth = 3;
  ctx.stroke();

  ctx.translate(141, 33.5);
  ctx.scale(0.25, 0.25);
  ctx.fillStyle = '#ffffff';
  ctx.beginPath();
  ctx.roundRect(0, 0, 14, 80, 7);
  ctx.fill();
  ctx.fill(new Path('M20 41C34 37 46 23 60 8C68 25 52 47 22 49C18 49 17 42 20 41Z'));
  ctx.fill(new Path('M22 55C38 54 54 62 64 72C60 83 48 83 40 78C32 73 25 67 20 62C17 58 18 55 22 55Z'));
  ctx.beginPath();
  ctx.arc(73, 40, 8, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}

export function drawPearl(ctx, x, y, w, h, radius) {
  const conic = ctx.createConicGradient((120 * Math.PI) / 180, x + w * 0.55, y + h * 0.5);
  const stops = [[0, '#ddd3f8'], [0.16, '#d2e9fa'], [0.32, '#dcf5e2'], [0.47, '#faf4cf'], [0.62, '#f9dbe6'], [0.78, '#ddd3f8'], [0.9, '#dbdee6'], [1, '#ddd3f8']];
  for (const [offset, color] of stops) conic.addColorStop(offset, color);
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, radius);
  ctx.fillStyle = conic;
  ctx.fill();
}

function shade(hex, amount) {
  const n = Number.parseInt(hex.slice(1), 16);
  const target = amount >= 0 ? 255 : 0;
  const k = Math.abs(amount);
  const channel = (shift) => Math.round(((n >> shift) & 255) * (1 - k) + target * k);
  return `rgb(${channel(16)} ${channel(8)} ${channel(0)})`;
}

export function drawHoloFlat(ctx, color, x, y, w, h, radius) {
  ctx.save();
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, radius);
  ctx.clip();
  const base = ctx.createLinearGradient(x, y, x + w * 0.35, y + h);
  base.addColorStop(0, shade(color, 0.14));
  base.addColorStop(0.45, color);
  base.addColorStop(1, shade(color, -0.4));
  ctx.fillStyle = base;
  ctx.fillRect(x, y, w, h);
  const reach = Math.max(w, h) * 0.75;
  const glow = ctx.createRadialGradient(x + w * 0.9, y, 0, x + w * 0.9, y, reach);
  glow.addColorStop(0, 'rgba(255,255,255,0.34)');
  glow.addColorStop(1, 'rgba(255,255,255,0)');
  ctx.fillStyle = glow;
  ctx.fillRect(x, y, w, h);
  const band = ctx.createLinearGradient(x, y, x + w, y + h * 0.55);
  for (const [offset, tint] of [[0.28, 'rgba(255,255,255,0)'], [0.42, 'rgba(255,255,255,0.18)'], [0.5, 'rgba(255,190,235,0.14)'], [0.58, 'rgba(170,225,255,0.16)'], [0.72, 'rgba(255,255,255,0)']]) band.addColorStop(offset, tint);
  ctx.fillStyle = band;
  ctx.fillRect(x, y, w, h);
  ctx.strokeStyle = 'rgba(255,255,255,0.045)';
  ctx.lineWidth = 1;
  ctx.beginPath();
  const step = 14;
  for (let d = -h; d < w; d += step) { ctx.moveTo(x + d, y + h); ctx.lineTo(x + d + h * 0.7, y); }
  ctx.stroke();
  ctx.restore();
}

/** The logo as an element, `size` pixels high. `id`: its gradient's, alone in the page. */
const logo = (size, id) => `<svg height="${size}" width="${(size * 176) / 138}" viewBox="-3 5 176 138" aria-hidden="true">
  <linearGradient id="${id}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff5ea8"/><stop offset="0.55" stop-color="#a855f7"/><stop offset="1" stop-color="#38bdf8"/></linearGradient>
  <g fill="none" stroke-width="2.2"><path d="${LOGO_NUMBER}" transform="translate(0 -28)" stroke="#38bdf8"/><path d="${LOGO_NUMBER}" transform="translate(0 -15)" stroke="#a855f7"/></g>
  <path d="${LOGO_NUMBER}" fill="url(#${id})" stroke="#fff" stroke-width="4" paint-order="stroke"/>
  <rect x="18" y="109" width="132" height="30" rx="15" fill="#17181c"/><path d="${LOGO_WORD}" fill="#fff"/>
  <circle cx="151" cy="44" r="20" fill="#17181c" stroke="#fff" stroke-width="3"/>
  <g transform="translate(141 33.5) scale(0.25)" fill="#fff"><rect width="14" height="80" rx="7"/><path d="M20 41C34 37 46 23 60 8C68 25 52 47 22 49C18 49 17 42 20 41Z"/><path d="M22 55C38 54 54 62 64 72C60 83 48 83 40 78C32 73 25 67 20 62C17 58 18 55 22 55Z"/><circle cx="73" cy="40" r="8"/></g>
</svg>`;

/** The outline of the sticker: 14 scallops around 46 % of its box. */
const SCALLOPS = Array.from({ length: 168 }, (_, i) => {
  const angle = (i / 168) * Math.PI * 2;
  const reach = 46.5 + 3 * Math.abs(Math.sin(angle * 7));
  return `${(50 + reach * Math.cos(angle)).toFixed(2)}% ${(50 + reach * Math.sin(angle)).toFixed(2)}%`;
}).join(', ');

/** Fills `holder` (`.wr-sticker`) with the pearly sticker, `size` pixels wide. */
export function stick(holder, size) {
  holder.style.width = `${size}px`;
  holder.style.height = `${size}px`;
  holder.innerHTML = `<span class="wr-sticker__face holo-sticker"></span><span class="wr-sticker__logo">${logo(size * 0.62, `wr-logo-${size}`)}</span>`;
  holder.firstElementChild.style.clipPath = `polygon(${SCALLOPS})`;
}

/** The logo alone, `size` pixels high. */
export function drawLogoIn(holder, size) {
  holder.innerHTML = logo(size, `wr-logo-alone-${size}`);
}

let isShining = false;

/** The shine of the pearly stickers follows the pointer, from page to page. */
export function shineUnderPointer() {
  if (isShining) return;
  isShining = true;
  addEventListener('pointermove', ({ target, clientX, clientY }) => {
    const sticker = target instanceof Element ? target.closest('.holo-sticker') : null;
    if (!sticker || isCalm()) return;
    const box = sticker.getBoundingClientRect();
    sticker.style.setProperty('--hx', ((clientX - box.left) / box.width).toFixed(3));
    sticker.style.setProperty('--hy', ((clientY - box.top) / box.height).toFixed(3));
  });
}

// The scenes of the archetypes.
const svg = (w, h, body, defs = '') =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}"><defs>${defs}</defs>${body}</svg>`;

const svgDataUri = (source) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(source)}`;

const lg = (id, a, b, vertical = true) =>
  `<linearGradient id="${id}" x1="0" y1="0" x2="${vertical ? 0 : 1}" y2="${vertical ? 1 : 0}"><stop offset="0" stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient>`;
const rg = (id, a, b) =>
  `<radialGradient id="${id}"><stop offset="0" stop-color="${a}"/><stop offset="1" stop-color="${b}" stop-opacity="0"/></radialGradient>`;

function blob(x, y, scale = 1, color = '#232741', o = {}) {
  const d = o.look ?? 0;
  const eyes = o.closed
    ? `<path d="M${-11 + d * 4} -6 q5 4 10 0 M${3 + d * 4} -6 q5 4 10 0" stroke="#fff" stroke-width="3.2" fill="none" stroke-linecap="round"/>`
    : `<ellipse cx="${-6 + d * 4}" cy="-6" rx="4.6" ry="6" fill="#fff"/><ellipse cx="${8 + d * 4}" cy="-6" rx="4.6" ry="6" fill="#fff"/><circle cx="${-5.2 + d * 5.5}" cy="-5" r="2.4" fill="${color}"/><circle cx="${8.8 + d * 5.5}" cy="-5" r="2.4" fill="${color}"/>`;
  const cheeks = o.cheek
    ? `<circle cx="${-14 + d * 3}" cy="6" r="4" fill="${o.cheek}" opacity=".55"/><circle cx="${18 + d * 3}" cy="6" r="4" fill="${o.cheek}" opacity=".55"/>`
    : '';
  return `<g transform="translate(${x} ${y}) scale(${scale}) rotate(${o.rot ?? 0})">${o.noShadow ? '' : '<ellipse cx="0" cy="34" rx="26" ry="5" fill="#000" opacity=".16"/>'}<path d="M-24 30 C-28 4 -22 -30 0 -30 C22 -30 28 4 24 30 Z" fill="${color}"/>${cheeks}${eyes}${o.extra ?? ''}</g>`;
}

function stars(n, w, h, seed = 7, color = '#fff') {
  let r = seed;
  const rand = () => (r = (r * 9301 + 49297) % 233280) / 233280;
  let out = '';
  for (let i = 0; i < n; i++) out += `<circle cx="${(rand() * w).toFixed(1)}" cy="${(rand() * h).toFixed(1)}" r="${(rand() * 1.6 + 0.5).toFixed(1)}" fill="${color}" opacity="${(rand() * 0.6 + 0.35).toFixed(2)}"/>`;
  return out;
}

const frame = (id, body, defs) =>
  svg(480, 360, `<clipPath id="c${id}"><rect width="480" height="360" rx="28"/></clipPath><g clip-path="url(#c${id})">${body}</g>`, defs);

const ART = {
  night_owl: () => frame('n', `<rect width="480" height="360" fill="url(#gn)"/>${stars(46, 480, 190, 3)}
 <path d="M386 58a34 34 0 1 0 26 56a28 28 0 1 1-26-56z" fill="#fde68a"/>
 <rect x="60" y="40" width="150" height="120" rx="10" fill="#1e1b4b" opacity=".5"/><path d="M135 40v120M60 100h150" stroke="#312e81" stroke-width="6"/>${stars(10, 150, 120, 11)}
 <rect x="0" y="262" width="480" height="98" fill="#1c1840"/><rect x="88" y="250" width="320" height="16" rx="6" fill="#2e2a63"/>
 <path d="M300 250 L230 150 L420 150 Z" fill="url(#gl)" opacity=".9"/>
 <rect x="280" y="150" width="120" height="84" rx="10" fill="#a78bfa"/><rect x="288" y="158" width="104" height="68" rx="6" fill="#ede9fe"/>
 <rect x="298" y="170" width="54" height="7" rx="3.5" fill="#7c3aed"/><rect x="298" y="184" width="80" height="7" rx="3.5" fill="#c4b5fd"/><rect x="298" y="198" width="66" height="7" rx="3.5" fill="#c4b5fd"/>
 <rect x="330" y="234" width="20" height="16" fill="#4c1d95"/>
 ${blob(210, 218, 1.55, '#2a2560', { look: 0.8 })}
 <rect x="132" y="228" width="26" height="22" rx="5" fill="#f5f3ff"/><path d="M158 233q10 0 10 7t-10 7" stroke="#f5f3ff" stroke-width="4" fill="none"/>
 <path d="M139 222q-4-8 2-14M149 222q-4-8 2-14" stroke="#ddd6fe" stroke-width="2.5" fill="none" stroke-linecap="round" opacity=".7"/>`,
    lg('gn', '#14123a', '#4c1d95') + lg('gl', '#c4b5fd', '#c4b5fd00')),

  early_bird: () => frame('l', `<rect width="480" height="360" fill="url(#gs)"/><circle cx="240" cy="236" r="120" fill="url(#gh)"/>
 <circle cx="240" cy="236" r="58" fill="#fff7d6"/>
 <path d="M0 236 C90 196 150 214 240 228 C330 242 400 200 480 214 V360 H0Z" fill="#f59e0b" opacity=".55"/>
 <path d="M0 262 C110 236 180 258 260 262 C350 266 420 240 480 250 V360 H0Z" fill="#c2410c"/>
 <path d="M0 300 C120 284 240 300 480 290 V360 H0Z" fill="#7c2d12"/>
 ${blob(170, 262, 1.5, '#5b1f0a', { look: 0.5, cheek: '#fb923c' })}
 <rect x="226" y="246" width="34" height="30" rx="7" fill="#fff"/><path d="M260 252q13 0 13 9t-13 9" stroke="#fff" stroke-width="5" fill="none"/>
 <path d="M236 238q-6-10 2-18M248 238q-6-10 2-18" stroke="#fff" stroke-width="3" fill="none" stroke-linecap="round" opacity=".8"/>
 <path d="M330 120l14-6M350 140l14-6M318 98l12-8" stroke="#7c2d12" stroke-width="3" stroke-linecap="round" opacity=".35"/>`,
    lg('gs', '#fde68a', '#fb923c') + rg('gh', '#fff7d6', '#fde68a')),

  adventurer: () => frame('a', `<rect width="480" height="360" fill="url(#ga)"/>
 <path d="M-20 250 L110 90 L200 200 L280 120 L400 250Z" fill="#6ee7b7" opacity=".55"/>
 <path d="M60 300 L230 70 L400 300Z" fill="#047857"/><path d="M230 70 L262 114 L244 106 L230 122 L214 104 L198 112Z" fill="#ecfdf5"/>
 <path d="M230 70 V30" stroke="#022c22" stroke-width="4"/><path d="M232 30 h34 l-8 9 l8 9 h-34z" fill="#f59e0b"/>
 <path d="M0 290 C120 270 360 300 480 280 V360 H0Z" fill="#065f46"/>
 <path d="M120 360 C170 320 230 330 240 300 S300 250 310 230" stroke="#a7f3d0" stroke-width="10" fill="none" stroke-dasharray="2 16" stroke-linecap="round"/>
 ${blob(140, 292, 1.45, '#064e3b', { look: 0.6 })}
 <path d="M168 300 L210 238" stroke="#e5e7eb" stroke-width="7" stroke-linecap="round"/><path d="M160 296 l18 12" stroke="#f59e0b" stroke-width="7" stroke-linecap="round"/>
 <path d="M360 90q8-6 16 0q8-6 16 0M396 116q6-5 12 0q6-5 12 0" stroke="#065f46" stroke-width="3" fill="none" stroke-linecap="round"/>`,
    lg('ga', '#d1fae5', '#34d399')),

  voice_pillar: () => frame('v', `<rect width="480" height="360" fill="url(#gv)"/>
 ${[150, 120, 90].map((r, i) => `<circle cx="240" cy="190" r="${r}" fill="none" stroke="#22d3ee" stroke-width="3" opacity="${0.18 + i * 0.14}"/>`).join('')}
 ${blob(240, 214, 2, '#083344', { closed: true, cheek: '#22d3ee', noShadow: true, extra: '<path d="M-30 -8 C-30 -50 30 -50 30 -8" stroke="#22d3ee" stroke-width="7" fill="none"/><rect x="-38" y="-14" width="14" height="26" rx="7" fill="#22d3ee"/><rect x="24" y="-14" width="14" height="26" rx="7" fill="#22d3ee"/>' })}
 <rect x="350" y="150" width="34" height="64" rx="17" fill="#ecfeff"/><path d="M342 196q25 30 50 0M367 226v42M346 268h42" stroke="#ecfeff" stroke-width="6" fill="none" stroke-linecap="round"/>
 <path d="M96 170v40M110 156v68M124 176v28M82 182v16" stroke="#a5f3fc" stroke-width="7" stroke-linecap="round"/>
 <rect x="0" y="300" width="480" height="60" fill="#083344" opacity=".6"/>`,
    lg('gv', '#0e7490', '#164e63')),

  marathoner: () => frame('m', `<rect width="480" height="360" fill="url(#gm)"/>
 <path d="M190 120 L-80 360 H560 L290 120Z" fill="#c2410c"/>
 ${[0, 1, 2, 3].map((i) => `<path d="M${206 + i * 23} 120 L${-20 + i * 170} 360" stroke="#fed7aa" stroke-width="3" opacity=".8"/>`).join('')}
 <path d="M150 170 H330" stroke="#fff" stroke-width="10"/><path d="M150 170 H330" stroke="#ea580c" stroke-width="10" stroke-dasharray="14 14"/>
 <rect x="142" y="140" width="8" height="80" fill="#7c2d12"/><rect x="330" y="140" width="8" height="80" fill="#7c2d12"/>
 ${blob(244, 262, 1.6, '#431407', { look: 0, rot: -8, cheek: '#fb923c' })}
 <path d="M186 250h-40M190 268h-56M196 286h-36" stroke="#fff" stroke-width="5" stroke-linecap="round" opacity=".75"/>
 <g transform="translate(340 40)"><rect width="104" height="84" rx="10" fill="#fff"/><rect width="104" height="22" rx="10" fill="#ea580c"/><rect y="12" width="104" height="10" fill="#ea580c"/>
 ${Array.from({ length: 12 }, (_, i) => `<path d="M${14 + (i % 4) * 24} ${38 + Math.floor(i / 4) * 16} l5 5 l9-10" stroke="#ea580c" stroke-width="3.2" fill="none" stroke-linecap="round"/>`).join('')}</g>`,
    lg('gm', '#ffedd5', '#fdba74')),

  connector: () => frame('c', `<rect width="480" height="360" fill="url(#gc)"/>
 ${(() => {
   const points = [[90, 90], [390, 80], [70, 250], [410, 260], [240, 60], [150, 320], [340, 320]];
   const colors = ['#1d4ed8', '#0891b2', '#7c3aed', '#059669', '#e11d48', '#ea580c', '#2563eb'];
   return points.map(([x, y]) => `<path d="M240 200 L${x} ${y}" stroke="#bfdbfe" stroke-width="4" stroke-dasharray="1 10" stroke-linecap="round"/>`).join('')
     + '<path d="M90 90 L240 60 L390 80 M70 250 L150 320 M340 320 L410 260" stroke="#93c5fd" stroke-width="3" opacity=".6"/>'
     + points.map(([x, y], i) => blob(x, y - 6, 0.72, colors[i], { look: (240 - x) / 200, noShadow: true })).join('');
 })()}
 <circle cx="240" cy="200" r="62" fill="#eff6ff" opacity=".25"/>
 ${blob(240, 200, 1.35, '#172554', { cheek: '#60a5fa', noShadow: true })}`,
    lg('gc', '#1e3a8a', '#2563eb')),

  vibe_maker: () => frame('b', `<rect width="480" height="360" fill="url(#gb)"/>
 ${blob(240, 236, 1.8, '#4c0519', { closed: true, cheek: '#fb7185' })}
 ${([[96, 96, 'h'], [380, 84, 'f'], [70, 226, 'f'], [410, 214, 'h'], [160, 48, 's'], [330, 168, 's'], [124, 160, 'x'], [360, 288, 'x'], [96, 300, 'h']]).map(([x, y, k], i) => `<g transform="translate(${x} ${y}) rotate(${(i % 3 - 1) * 10})"><rect x="-30" y="-24" width="60" height="48" rx="16" fill="#fff"/><path d="M-6 24 l6 10 l6-10z" fill="#fff"/>${
    k === 'h' ? '<path d="M0 12 C-22 -2 -14 -18 0 -8 C14 -18 22 -2 0 12Z" fill="#e11d48"/>'
      : k === 'f' ? '<path d="M0 14 C-14 14 -16 -2 -4 -14 C-4 -4 4 -4 2 -12 C14 -2 14 14 0 14Z" fill="#f97316"/><path d="M0 14 C-6 14 -6 6 0 0 C6 6 6 14 0 14Z" fill="#fde047"/>'
        : k === 's' ? '<path d="M0 -14 L4 -4 L15 -4 L6 3 L10 14 L0 7 L-10 14 L-6 3 L-15 -4 L-4 -4Z" fill="#f59e0b"/>'
          : '<circle r="13" fill="#fde047"/><path d="M-6 -2v-2M6 -2v-2M-7 4q7 7 14 0" stroke="#4c0519" stroke-width="3" fill="none" stroke-linecap="round"/>'}</g>`).join('')}`,
    lg('gb', '#fb7185', '#be123c')),

  giveaway_hunter: () => frame('g', `<rect width="480" height="360" fill="url(#gg)"/>
 ${[[80, 70, -20], [390, 60, 16], [60, 200, 10], [420, 190, -12], [150, 40, 8]].map(([x, y, r]) => `<g transform="translate(${x} ${y}) rotate(${r})"><rect x="-34" y="-17" width="68" height="34" rx="6" fill="#fef3c7"/><circle cx="-34" cy="0" r="7" fill="url(#gg)"/><circle cx="34" cy="0" r="7" fill="url(#gg)"/><path d="M-14 -17v34" stroke="#f59e0b" stroke-width="2" stroke-dasharray="3 4"/></g>`).join('')}
 <rect x="230" y="200" width="160" height="110" rx="10" fill="#7c3aed"/><rect x="220" y="176" width="180" height="36" rx="8" fill="#8b5cf6"/>
 <rect x="298" y="176" width="24" height="134" fill="#fde047"/><path d="M310 176 C280 130 250 160 300 176 M310 176 C340 130 370 160 320 176" stroke="#fde047" stroke-width="9" fill="none"/>
 ${blob(150, 268, 1.5, '#2e1065', { look: 0.8, cheek: '#c4b5fd', extra: '<g transform="translate(30 -4) rotate(-14)"><rect x="-4" y="-14" width="40" height="22" rx="4" fill="#fef3c7"/><circle cx="-4" cy="-3" r="4" fill="#2e1065"/></g>' })}`,
    lg('gg', '#06b6d4', '#6d28d9')),

  explorer: () => frame('e', `<rect width="480" height="360" fill="url(#ge)"/>
 <path d="M60 70 L180 40 L300 70 L420 40 V300 L300 330 L180 300 L60 330Z" fill="#ecfccb"/><path d="M180 40V300M300 70V330" stroke="#bef264" stroke-width="3"/>
 <path d="M60 70 L180 40 L180 300 L60 330Z" fill="#d9f99d"/><path d="M300 70 L420 40 V300 L300 330Z" fill="#d9f99d"/>
 <path d="M100 280 C150 230 140 170 210 160 S300 120 330 160 S360 110 380 90" stroke="#15803d" stroke-width="5" fill="none" stroke-dasharray="10 9" stroke-linecap="round"/>
 ${[[100, 280], [210, 160], [330, 160]].map(([x, y]) => `<g transform="translate(${x} ${y})"><circle r="15" fill="#15803d"/><path d="M-5 -7 l-2 14 M3 -7 l-2 14 M-8 -2 h14 M-9 4 h14" stroke="#fff" stroke-width="2.6" stroke-linecap="round"/></g>`).join('')}
 <path d="M380 90 l-12 -26 h24z" fill="#ef4444"/><circle cx="380" cy="62" r="9" fill="#ef4444"/><circle cx="380" cy="62" r="3.5" fill="#fff"/>
 ${blob(410, 300, 1.1, '#14532d', { look: -0.7, noShadow: true })}`,
    lg('ge', '#16a34a', '#065f46')),

  regular: () => frame('o', `<rect width="480" height="360" fill="url(#go)"/>
 <path d="M240 0V60" stroke="#7c2d12" stroke-width="3"/><path d="M210 60h60l14 30h-88z" fill="#fde68a"/><path d="M196 90 L120 250 H360 L284 90Z" fill="#fef3c7" opacity=".3"/>
 <rect x="60" y="34" width="120" height="70" rx="12" fill="#7c2d12"/><path d="M92 54 l-3 30 M108 54 l-3 30 M86 64 h28 M84 76 h28" stroke="#fdba74" stroke-width="5" stroke-linecap="round"/><path d="M126 66 h36 M126 80 h24" stroke="#fdba74" stroke-width="5" stroke-linecap="round"/>
 <rect x="0" y="236" width="480" height="20" fill="#7c2d12"/><rect x="0" y="256" width="480" height="104" fill="#9a3412"/>
 ${[40, 140, 240, 340, 440].map((x) => `<rect x="${x}" y="270" width="6" height="90" fill="#7c2d12"/>`).join('')}
 ${blob(220, 206, 1.45, '#431407', { look: 0.6, cheek: '#fb923c' })}
 <rect x="292" y="204" width="30" height="32" rx="6" fill="#fff"/><path d="M322 211q11 0 11 9t-11 9" stroke="#fff" stroke-width="4" fill="none"/>
 <rect x="358" y="214" width="22" height="22" rx="4" fill="#fde68a"/>`,
    lg('go', '#fdba74', '#ea580c')),

  habitue: () => frame('h', `<rect width="480" height="360" fill="url(#gh2)"/>
 <rect x="0" y="270" width="480" height="90" fill="#ddd6fe"/>
 <rect x="330" y="80" width="6" height="190" fill="#4c1d95"/><path d="M300 80h66l-12-44h-42z" fill="#fde68a"/><path d="M306 80 L270 270 H396 L360 80Z" fill="#fef9c3" opacity=".35"/>
 <path d="M110 280 V180 Q110 150 140 150 H300 Q330 150 330 180 V280Z" fill="#7c3aed"/><rect x="90" y="200" width="40" height="90" rx="18" fill="#6d28d9"/><rect x="310" y="200" width="40" height="90" rx="18" fill="#6d28d9"/>
 <rect x="120" y="232" width="200" height="40" rx="10" fill="#8b5cf6"/>
 ${blob(220, 212, 1.35, '#2e1065', { closed: true, cheek: '#c4b5fd', noShadow: true, extra: '<rect x="-22" y="8" width="44" height="30" rx="4" fill="#f5f3ff"/><path d="M0 8v30" stroke="#c4b5fd" stroke-width="2"/>' })}
 <rect x="40" y="200" width="44" height="70" rx="8" fill="#a78bfa"/><path d="M62 200 C40 160 50 130 62 120 C74 130 84 160 62 200Z" fill="#059669"/><path d="M62 200 C30 180 34 150 44 144 M62 200 C94 180 90 150 80 144" stroke="#047857" stroke-width="8" fill="none" stroke-linecap="round"/>`,
    lg('gh2', '#f5f3ff', '#c4b5fd')),
};

const memo = new Map();

function archetypeSvg(id) {
  return (ART[id] ?? ART.habitue)();
}

export function archetypeArt(id) {
  let uri = memo.get(id);
  if (!uri) memo.set(id, (uri = svgDataUri(archetypeSvg(id))));
  return uri;
}
