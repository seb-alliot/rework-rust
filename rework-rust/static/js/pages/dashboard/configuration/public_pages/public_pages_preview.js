// The server's public page, dressed with the look as it is edited. The rules
// are those of the page itself (`publicTheme.ts` and `PublicShell.svelte`).
import { onPage } from 'kotbo/page';

onPage('[data-public-preview]', (preview, signal) => {
  // Drawn again by the server once it is saved.
  const LOOK = '[data-public-look]';
  let form = document.querySelector(LOOK);
  const { server, icon } = preview.dataset;
  const part = Object.fromEntries([...preview.querySelectorAll('[data-part]')].map((element) => [element.dataset.part, element]));
  const written = new CSSStyleSheet();
  document.adoptedStyleSheets.push(written);
  signal.addEventListener('abort', () => {
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter((sheet) => sheet !== written);
  }, { once: true });

  const value = (name) => form.elements[name].value.trim();

  /** What reads on `color`: white, or nearly black on a light one. */
  function readableOn(color) {
    const [red, green, blue] = [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16) / 255);
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue > 0.6 ? '#09090b' : '#ffffff';
  }

  function variables() {
    const [accent, background, card, text, font] = ['accentColor', 'backgroundColor', 'cardColor', 'textColor', 'fontFamily'].map(value);
    const shade = (color, share, other) => `color-mix(in srgb, ${color} ${share}%, var(--${other}))`;
    return {
      '--primary-color': accent,
      '--on-primary-color': accent && readableOn(accent),
      '--surface': background,
      '--surface-container-lowest': card,
      '--surface-container-low': card,
      '--surface-container': card && shade(card, 90, 'on-surface'),
      '--surface-container-high': card && shade(card, 82, 'on-surface'),
      '--on-surface': text,
      '--on-surface-variant': text && shade(text, 62, 'surface'),
      '--pub-radius': `${value('borderRadius')}px`,
      '--pub-font': font && `"${font}", system-ui, sans-serif`,
    };
  }

  /** Shows the image at `address`, unless it isn't one the bot keeps. */
  function show(image, address) {
    const isKept = address.startsWith('https://');
    if (isKept && image.getAttribute('src') !== address) image.src = address;
    image.hidden = !isKept;
    return isKept;
  }

  function draw() {
    for (const [name, set] of Object.entries(variables())) {
      if (set) preview.style.setProperty(name, set);
      else preview.style.removeProperty(name);
    }
    preview.dataset.bg = value('background');
    preview.dataset.glass = form.elements.glass.checked;
    preview.classList.toggle('pub-compact', value('density') === 'compact');
    const name = value('siteTitle') || server;
    part.title.textContent = name;
    part.initials.textContent = name.slice(0, 2).toUpperCase();
    part.initials.hidden = show(part.logo, value('logoUrl') || icon);
    show(part.banner, value('bannerUrl'));
    part.welcome.textContent = value('welcomeText');
    part.welcome.hidden = !value('welcomeText');
    const radius = form.querySelector('[data-radius]');
    radius.textContent = radius.dataset.radius.replace('{px}', value('borderRadius'));
    // Kept to the preview: the dashboard around it doesn't change.
    written.replaceSync(`@scope (.pub-root) { ${value('customCss')} }`);
  }

  part.logo.addEventListener('error', () => {
    part.logo.hidden = true;
    part.initials.hidden = false;
  });
  part.banner.addEventListener('error', () => { part.banner.hidden = true; });
  document.addEventListener('click', ({ target }) => {
    if (!target.closest('[data-forgets-look]')) return;
    const usual = { borderRadius: form.dataset.usualRadius, background: 'plain', density: 'comfortable' };
    for (const field of form.elements) {
      // Neither the token nor the name of the form is part of the look.
      if (!field.name || field.type === 'hidden' && !field.closest('.optional-color')) continue;
      if (field.type === 'checkbox') field.checked = false;
      else if (field.type === 'radio') field.checked = field.value === usual[field.name];
      else field.value = usual[field.name] ?? '';
    }
    form.dispatchEvent(new CustomEvent('kotbo:filled', { bubbles: true }));
    draw();
  }, { signal });
  for (const type of ['input', 'change']) {
    document.addEventListener(type, ({ target }) => target.closest(LOOK) && draw(), { signal });
  }
  document.addEventListener('kotbo:replaced', () => {
    form = document.querySelector(LOOK);
    draw();
  }, { signal });
  draw();
});
