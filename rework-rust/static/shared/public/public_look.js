// The looks a server gives to its public pages: the theme of a form
// (`formTheme.ts` in the Svelte dashboard) and the one of the server's pages
// (`publicTheme.ts`). The API checks both; they are only applied here.
import { readOrNull } from 'kotbo/read';

const sheets = new Map();

/** The style sheet `name` of the page, replaced by `css`. A sheet made here needs no `<style>`. */
export function adoptCss(name, css) {
  if (!sheets.has(name)) {
    const sheet = new CSSStyleSheet();
    sheets.set(name, sheet);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  }
  sheets.get(name).replaceSync(String(css ?? '').replace(/</g, ''));
}

const FORM_VARS = ['--form-color', '--form-on-color', '--form-bg', '--form-card', '--form-text', '--form-font', '--form-radius', 'background', 'font-family'];

/** The rules of a form's theme, before its own CSS which may change them all. */
function formRules(theme) {
  if (!theme) return '';
  const rules = [];
  if (theme.cardColor) rules.push(`.pf-root .pf-card{background:${theme.cardColor} !important;}`);
  if (theme.glass) rules.push(`.pf-root .pf-card{backdrop-filter:blur(14px);-webkit-backdrop-filter:blur(14px);background:color-mix(in srgb, ${theme.cardColor || '#151823'} 65%, transparent) !important;border:1px solid rgba(255,255,255,0.08) !important;}`);
  if (theme.borderRadius !== undefined && theme.borderRadius !== null) rules.push(`.pf-root .pf-card{border-radius:${theme.borderRadius}px !important;}`);
  if (theme.textColor) {
    rules.push(`.pf-root .pf-card, .pf-root .pf-card :is(h1,h2,h3,label,span,p,td,th){color:${theme.textColor} !important;}`);
    rules.push('.pf-root .pf-card .pf-error, .pf-root .pf-card .pf-error *{color:#f43f5e !important;}');
  }
  if (theme.fontFamily) rules.push(`.pf-root, .pf-root input, .pf-root textarea, .pf-root select, .pf-root button{font-family:'${theme.fontFamily}', system-ui, sans-serif;}`);
  return rules.join('\n');
}

/** The red, green and blue of a color written `#rgb` or `#rrggbb`, from 0 to 1. */
function lightsOf(color) {
  const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})/i.exec(String(color).trim())?.[1];
  if (!hex) return null;
  const full = hex.length === 3 ? hex.replace(/./g, (c) => c + c) : hex;
  return [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16) / 255);
}

/** White as long as it reads on `accent` (4.5 to 1, as WCAG counts), else black. */
function textOnAccent(accent) {
  const [r, g, b] = (lightsOf(accent) ?? [0, 0, 0]).map((light) => (light <= 0.04045 ? light / 12.92 : ((light + 0.055) / 1.055) ** 2.4));
  return 1.05 / (0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05) >= 4.5 ? '#ffffff' : '#000000';
}

/** Dresses `root` (`.pf-root`) with a form's `theme` and its own `css`. */
export function dressForm(root, theme, accent, css) {
  for (const name of FORM_VARS) root.style.removeProperty(name);
  const look = theme ?? {};
  const set = (name, value) => root.style.setProperty(name, value);
  const color = look.accentColor || accent || '#6366f1';
  set('--form-color', color);
  set('--form-on-color', textOnAccent(color));
  if (look.backgroundColor) {
    set('--form-bg', look.backgroundColor);
    set('background', look.backgroundColor);
  }
  if (look.cardColor) set('--form-card', look.cardColor);
  if (look.textColor) set('--form-text', look.textColor);
  if (look.fontFamily) {
    set('--form-font', `'${look.fontFamily}', system-ui, sans-serif`);
    set('font-family', 'var(--form-font)');
  }
  if (look.borderRadius !== undefined && look.borderRadius !== null) set('--form-radius', `${look.borderRadius}px`);
  adoptCss('form', [formRules(theme), css || ''].filter(Boolean).join('\n'));
}

/** White or nearly black, whichever is read on `color`. */
function readableOn(color) {
  const lights = lightsOf(color);
  if (!lights) return '#ffffff';
  const [r, g, b] = lights;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.6 ? '#09090b' : '#ffffff';
}

/** Dresses `root` (`.pub-root`) with the `theme` of a server's public pages. */
export function dressServerPage(root, theme) {
  if (!theme) return;
  const set = (names, value) => names.forEach((name) => root.style.setProperty(name, value));
  if (theme.accentColor) {
    set(['--primary-color', '--on-primary-container-color'], theme.accentColor);
    set(['--on-primary-color'], readableOn(theme.accentColor));
    set(['--primary-container-color'], `color-mix(in srgb, ${theme.accentColor} 18%, var(--surface))`);
  }
  if (theme.backgroundColor) set(['--surface', '--background'], theme.backgroundColor);
  if (theme.cardColor) {
    set(['--surface-container-lowest', '--surface-container-low'], theme.cardColor);
    set(['--surface-container'], `color-mix(in srgb, ${theme.cardColor} 90%, var(--on-surface))`);
    set(['--surface-container-high'], `color-mix(in srgb, ${theme.cardColor} 82%, var(--on-surface))`);
  }
  if (theme.textColor) {
    set(['--on-surface', '--on-background'], theme.textColor);
    set(['--on-surface-variant'], `color-mix(in srgb, ${theme.textColor} 62%, var(--surface))`);
  }
  if (theme.borderRadius !== undefined && theme.borderRadius !== null) set(['--pub-radius'], `${theme.borderRadius}px`);
  if (theme.fontFamily) set(['--pub-font'], `'${theme.fontFamily}', system-ui, sans-serif`);
  root.dataset.bg = theme.background ?? 'plain';
  if (theme.glass) root.dataset.glass = 'true';
  root.classList.toggle('pub-compact', theme.density === 'compact');
  adoptCss('server', theme.customCss);
}

/** An element `name` with its `props` and what it holds; nothing is read as HTML. */
export function made(name, props = {}, ...content) {
  const element = document.createElement(name);
  for (const [key, value] of Object.entries(props)) {
    if (value === undefined || value === null || value === false) continue;
    if (key === 'class') element.className = value;
    else if (key === 'data') Object.assign(element.dataset, value);
    else if (key in element) element[key] = value;
    else element.setAttribute(key, value === true ? '' : value);
  }
  element.append(...content.flat().filter((one) => one !== null && one !== undefined && one !== false));
  return element;
}

/** `text` with each `{key}` replaced by its value. */
export const filled = (text, values) => Object.entries(values).reduce((whole, [key, value]) => whole.replaceAll(`{${key}}`, String(value)), text ?? '');

const YEAR = 365 * 24 * 60 * 60;

// The choices of `components/public/shell.html`, kept under the keys of the
// dashboard.
document.addEventListener('click', ({ target }) => {
  if (!(target instanceof Element)) return;
  const language = target.closest('[data-shell-language]');
  if (language && language.getAttribute('aria-pressed') !== 'true') {
    const secure = location.protocol === 'https:' ? '; secure' : '';
    document.cookie = `lang=${language.dataset.shellLanguage}; path=/; max-age=${YEAR}; samesite=lax${secure}`;
    localStorage.setItem('PARAGLIDE_LOCALE', language.dataset.shellLanguage);
    location.reload();
  } else if (target.closest('[data-shell-theme]')) {
    localStorage.setItem('kotbo_theme', document.documentElement.classList.contains('dark') ? 'light' : 'dark');
    window.kotboLooks.apply();
  }
});

/**
 * Names and dresses the frame `shell` (`[data-public-shell]`) for the server
 * `serverId`, whose look is read once. `guildName` and `guildIcon`: what the
 * page already knows of the server.
 */
export async function openShell(shell, { serverId, guildName, guildIcon, subtitle }) {
  const part = (name) => shell.querySelector(`[data-shell="${name}"]`);
  if (subtitle) part('subtitle').textContent = subtitle;
  const known = await readOrNull(`/api/public/guilds/${encodeURIComponent(serverId)}/theme`);
  const theme = known?.theme ?? null;
  const name = theme?.siteTitle || guildName || known?.guildName || 'Kotbo';
  const logo = theme?.logoUrl || guildIcon || known?.guildIcon || null;
  part('name').textContent = name;
  part('initials').textContent = name.slice(0, 2).toUpperCase();
  part('initials').hidden = Boolean(logo);
  part('logo').hidden = !logo;
  if (logo) part('logo').src = logo;
  part('banner').hidden = !theme?.bannerUrl;
  if (theme?.bannerUrl) part('banner').src = theme.bannerUrl;
  part('welcome').textContent = theme?.welcomeText ?? '';
  part('welcome').hidden = !theme?.welcomeText;
  dressServerPage(shell, theme);
}
