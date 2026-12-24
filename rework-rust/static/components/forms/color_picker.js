// `components/forms/color_picker.html`: `FormColorPicker.svelte` and `color.ts` of
// `@kotbo/ui`. The color changes once it is applied.
const FIRST = '#5865f2';

/** `#abc`, `abc` or `#aabbcc` as `#aabbcc`, or nothing. */
export function normalizeHex(written) {
  let code = (written ?? '').trim().replace(/^#/, '');
  if (/^[0-9a-f]{3}$/i.test(code)) code = code.replace(/./g, '$&$&');
  return /^[0-9a-f]{6}$/i.test(code) ? `#${code.toLowerCase()}` : null;
}

/** The hue in degrees, the two others from 0 to 1. */
function toHsv(hex) {
  const [r, g, b] = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255);
  const max = Math.max(r, g, b);
  const spread = max - Math.min(r, g, b);
  let h = 0;
  if (spread) {
    if (max === r) h = ((g - b) / spread) % 6;
    else if (max === g) h = (b - r) / spread + 2;
    else h = (r - g) / spread + 4;
    h = (h * 60 + 360) % 360;
  }
  return { h, s: max ? spread / max : 0, v: max };
}

function toHex({ h, s, v }) {
  const channel = (n) => {
    const k = (n + h / 60) % 6;
    return v - v * s * Math.max(0, Math.min(k, 4 - k, 1));
  };
  return `#${[5, 3, 1].map((n) => Math.round(channel(n) * 255).toString(16).padStart(2, '0')).join('')}`;
}

/** Puts `value` in the hidden field, and on its button. */
export function showColor(field, value) {
  field.value = value ?? '';
  const picker = field.closest('[data-color-picked]');
  picker.querySelector('.color-picker__swatch').style.background = normalizeHex(value) ?? 'transparent';
  const code = picker.querySelector('.color-picker__code');
  code.textContent = value || code.dataset.none;
}

let field;
let hsv = { h: 235, s: 0.64, v: 0.95 };
let written = FIRST;
const between = (number) => Math.min(1, Math.max(0, number));
const windowOf = () => document.getElementById('color-window');
const part = (name) => windowOf().querySelector(`[data-color-part="${name}"]`);

function paint() {
  const color = normalizeHex(written);
  const [saturation, brightness] = [hsv.s, hsv.v].map((share) => Math.round(share * 100));
  part('preview').style.backgroundColor = color ?? 'transparent';
  part('code').textContent = written;
  const pad = part('pad');
  pad.style.backgroundColor = toHex({ h: hsv.h, s: 1, v: 1 });
  pad.setAttribute('aria-valuenow', saturation);
  pad.setAttribute('aria-valuetext', `${saturation} % / ${brightness} %`);
  Object.assign(pad.firstElementChild.style, { left: `${hsv.s * 100}%`, top: `${(1 - hsv.v) * 100}%`, backgroundColor: color ?? 'transparent' });
  part('hue').value = Math.round(hsv.h);
  const hex = part('hex');
  if (hex.value !== written) hex.value = written;
  hex.setAttribute('aria-invalid', String(!color));
  for (const preset of windowOf().querySelectorAll('[data-color-preset]')) preset.classList.toggle('is-picked', preset.dataset.colorPreset.toLowerCase() === written.toLowerCase());
  windowOf().querySelector('[data-applies-color]').disabled = !color;
}

function setHex(hex) {
  written = hex;
  const color = normalizeHex(hex);
  if (color) {
    const next = toHsv(color);
    // A grey has no hue: the cursor keeps its own.
    hsv = next.s === 0 || next.v === 0 ? { ...next, h: hsv.h } : next;
  }
  paint();
}

function setHsv(change) {
  hsv = { ...hsv, ...change };
  written = toHex(hsv);
  paint();
}

function followPad({ clientX, clientY }) {
  const { left, top, width, height } = part('pad').getBoundingClientRect();
  setHsv({ s: between((clientX - left) / width), v: 1 - between((clientY - top) / height) });
}

document.addEventListener('click', async ({ target }) => {
  const opener = target.closest('[data-picks-color]');
  if (opener) {
    if (!windowOf()) return;
    field = opener.closest('[data-color-picked]').querySelector('input');
    part('dropper').hidden = !('EyeDropper' in window);
    setHex(normalizeHex(field.value) ?? FIRST);
    windowOf().showModal();
    return;
  }
  if (!target.closest('#color-window')) return;
  const preset = target.closest('[data-color-preset]');
  if (preset) setHex(preset.dataset.colorPreset);
  else if (target.closest('[data-color-part="dropper"]')) {
    try {
      setHex((await new window.EyeDropper().open()).sRGBHex);
    } catch {
      // Given up by the member.
    }
  } else if (target.closest('[data-applies-color]')) {
    const color = normalizeHex(written);
    if (!color) return;
    showColor(field, color);
    windowOf().close();
    for (const type of ['input', 'change']) field.dispatchEvent(new Event(type, { bubbles: true }));
  }
});

document.addEventListener('input', ({ target }) => {
  if (!target.closest('#color-window')) return;
  if (target.dataset.colorPart === 'hex') setHex(target.value);
  else if (target.dataset.colorPart === 'hue') setHsv({ h: Number(target.value) });
});

document.addEventListener('pointerdown', (event) => {
  const pad = event.target.closest('[data-color-part="pad"]');
  if (!pad) return;
  pad.setPointerCapture(event.pointerId);
  followPad(event);
});
document.addEventListener('pointermove', (event) => {
  if (event.buttons === 1 && event.target.closest?.('[data-color-part="pad"]')) followPad(event);
});

document.addEventListener('keydown', (event) => {
  if (!event.target.closest('[data-color-part="pad"]')) return;
  const step = event.shiftKey ? 0.1 : 0.02;
  const [s, v] = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] }[event.key] ?? [];
  if (s === undefined) return;
  event.preventDefault();
  setHsv({ s: between(hsv.s + s), v: between(hsv.v + v) });
});
