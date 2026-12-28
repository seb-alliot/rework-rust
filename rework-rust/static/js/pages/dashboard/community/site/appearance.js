// The look of the site: a theme and the owner's settings over it, a missing
// one being the theme's own. Each change redraws the preview; the form sends
// the settings as they are kept here. As `SiteAppearance.svelte` and
// `packages/shared/src/site/themes.ts`.
// The form that is there, drawn again once it is saved.
let form;
let preview;
let themes;
let theme;
let saved;
let sheet;
let settings;
let previewMode;
/** The fonts the page offers. */
let fonts;

const MODES = ['auto', 'light', 'dark'];
const BACKGROUNDS = ['plain', 'banner'];
// The themes of the first version: the nearest of today's, and its mode.
const OLD_THEMES = { verre: ['azur', 'auto'], clair: ['azur', 'light'], neon: ['aurore', 'dark'], nuit: ['documentation', 'dark'], arcade: ['braise', 'dark'] };

/** Black or white, whichever stands out most on `color` (WCAG luminance). */
function readableOn(color) {
  const channel = (at) => {
    const share = parseInt(color.slice(at, at + 2), 16) / 255;
    return share <= 0.03928 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  };
  const luminance = 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
  return (luminance + 0.05) / 0.05 >= 1.05 / (luminance + 0.05) ? '#0b0b0f' : '#ffffff';
}

/** The theme picked with the settings over it; one that is not valid is left out. */
function resolved() {
  const [known, oldMode] = OLD_THEMES[theme.value] ?? [theme.value];
  const base = themes.find(({ key }) => key === known) ?? themes[0];
  const among = (value, allowed) => (allowed.includes(value) ? value : undefined);
  const accent = typeof settings.accent === 'string' && /^#[0-9a-f]{6}$/i.test(settings.accent) ? settings.accent.toLowerCase() : base.accent;
  const radius = Number.isFinite(settings.radius) ? Math.min(24, Math.max(0, Math.round(settings.radius))) : base.radius;
  return {
    ...base,
    accent,
    radius,
    onAccent: readableOn(accent),
    mode: among(settings.mode, MODES) ?? oldMode ?? base.mode,
    font: among(settings.font, fonts) ?? base.font,
    heading_font: among(settings.headingFont, fonts) ?? base.heading_font,
    background: among(settings.background, BACKGROUNDS) ?? BACKGROUNDS[0],
  };
}

/** The Google Fonts sheet holding both fonts. */
function fontSheet(used) {
  const families = [...new Set(used)].map((family) => {
    const name = family.replace(/ /g, '+');
    // Google Fonts refuses the whole request for a weight a font lacks.
    if (family === 'Press Start 2P') return `family=${name}`;
    if (family === 'Lato' || family === 'Merriweather') return `family=${name}:wght@400;700`;
    return `family=${name}:wght@400;500;600;700`;
  });
  return `https://fonts.googleapis.com/css2?${families.join('&')}&display=swap`;
}

const slot = (name) => form.querySelector(`[data-slot="${name}"]`);
const shownIn = (name) => form.elements[name].value || slot(name).dataset.fromDiscord;

function paint() {
  const look = resolved();
  const palette = previewMode === 'dark' ? look.dark : look.light;
  const variables = {
    bg: palette.background, surface: palette.surface, 'surface-strong': palette.surface_strong, text: palette.text, muted: palette.muted,
    border: palette.border, header: palette.header, 'header-text': palette.header_text, footer: palette.footer, 'footer-text': palette.footer_text,
    accent: look.accent, 'on-accent': look.onAccent, radius: `${look.radius}px`, font: `"${look.font}"`, heading: `"${look.heading_font}"`,
  };
  for (const [name, value] of Object.entries(variables)) preview.style.setProperty(`--pv-${name}`, value);

  const banner = shownIn('bannerUrl');
  preview.style.setProperty('--pv-banner', banner ? `url("${banner.replace(/["\\]/g, '')}")` : 'none');
  preview.querySelector('[data-pv-hero]').classList.toggle('has-image', Boolean(banner));
  const logo = shownIn('logoUrl');
  const image = preview.querySelector('[data-pv-logo]');
  image.hidden = !logo;
  if (logo) image.src = logo;
  preview.querySelector('[data-pv-initial]').hidden = Boolean(logo);

  const href = fontSheet([look.font, look.heading_font]);
  if (sheet.getAttribute('href') !== href) sheet.href = href;

  for (const card of form.querySelectorAll('[data-theme]')) card.setAttribute('aria-pressed', String(card.dataset.theme === look.key));
  form.querySelector(`[name="mode"][value="${look.mode}"]`).checked = true;
  form.querySelector('[data-setting="accent"]').value = look.accent;
  form.querySelector('[data-accent-code]').textContent = look.accent;
  form.querySelector('[data-resets-accent]').hidden = !settings.accent;
  form.querySelector('[data-setting="radius"]').value = look.radius;
  form.querySelector('[data-radius-shown]').textContent = look.radius;
  form.querySelector('[data-setting="font"]').value = look.font;
  form.querySelector('[data-setting="headingFont"]').value = look.heading_font;
  form.querySelector('[data-setting="background"]').value = look.background;
}

/** Keeps the settings in the form, which then knows it has edits. */
function keep() {
  saved.value = JSON.stringify(settings);
  saved.dispatchEvent(new Event('change', { bubbles: true }));
  paint();
}

function showPreviewIn(mode) {
  previewMode = mode;
  document.querySelector(`[name="previewMode"][value="${mode}"]`).checked = true;
}

document.addEventListener('click', ({ target }) => {
  if (!form?.contains(target)) return;
  const card = target.closest('[data-theme]');
  if (card) {
    theme.value = card.dataset.theme;
    // The fine settings start again from the theme: an accent made for the old one doesn't follow.
    settings = {};
    showPreviewIn(resolved().mode === 'dark' ? 'dark' : 'light');
    keep();
  } else if (target.closest('[data-resets-accent]')) {
    delete settings.accent;
    keep();
  } else if (target.closest('[data-slot-resets]')) {
    setImage(target.closest('[data-slot]').dataset.slot, '');
  }
});

document.addEventListener('input', ({ target }) => {
  if (!form?.contains(target)) return;
  const { setting } = target.dataset;
  if (setting) {
    settings = { ...settings, [setting]: setting === 'radius' ? Number(target.value) : target.value };
    keep();
  } else if (target.name === 'mode') {
    settings = { ...settings, mode: target.value };
    if (target.value !== 'auto') showPreviewIn(target.value);
    keep();
  }
});

document.addEventListener('change', ({ target }) => {
  if (!form || target.name !== 'previewMode') return;
  previewMode = target.value;
  paint();
});

/** Puts `url` as the site's own logo, banner or favicon; none takes Discord's back. */
function setImage(name, url) {
  const part = slot(name);
  const field = form.elements[name];
  field.value = url;
  const shown = url || part.dataset.fromDiscord;
  const [image, none] = part.querySelector('.st-slot__shown').children;
  image.hidden = !shown;
  if (shown) image.src = shown;
  none.hidden = Boolean(shown);
  part.querySelector('[data-slot-said]').textContent = url ? part.dataset.ownText : part.dataset.discordText;
  part.querySelector('[data-slot-resets]').hidden = !url;
  field.dispatchEvent(new Event('change', { bubbles: true }));
  paint();
}

// `images.js` says which image of the library was picked, and for what.
document.addEventListener('kotbo:image-picked', ({ detail }) => setImage(detail.for, detail.url));

function connect(event) {
  const found = document.querySelector('[data-look][data-themes]');
  if (found === form) return;
  form = found;
  if (!form) return;
  preview = document.querySelector('[data-preview]');
  themes = JSON.parse(form.dataset.themes);
  ({ theme, themeSettings: saved } = form.elements);
  sheet = document.querySelector('[data-site-fonts]');
  settings = JSON.parse(saved.value);
  // Saved, the preview stays in the mode it was in.
  if (event?.target === document.getElementById('st-look')) showPreviewIn(previewMode);
  else previewMode = document.querySelector('[name="previewMode"]:checked').value;
  fonts = [...form.querySelector('[data-setting="font"]').options].map((option) => option.value);
  paint();
}

document.addEventListener('kotbo:replaced', connect);
connect();
