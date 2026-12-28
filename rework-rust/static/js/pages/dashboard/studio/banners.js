// The maker of banners, as `Banners.svelte` and `banner.ts`: an SVG that stands alone,
// shown as it is, and made a PNG to download it or to put it in a message.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { keepBanner } from 'kotbo/pending-banner';
import { openPage } from 'kotbo/show';
import { bindFields, showFields } from 'kotbo/studio-bound-fields';
import { addressOf, download, painted, pngOf, widthOf } from 'kotbo/studio-image-files';

const SIZES = {
  embed: { width: 1200, height: 400 },
  event: { width: 1600, height: 640 },
  server: { width: 960, height: 540 },
  icon: { width: 512, height: 512 },
  splash: { width: 1920, height: 1080 },
};
const FONT = "'Trebuchet MS', Arial, sans-serif";

onPage('[data-banners]', (page) => {
  const preview = page.querySelector('[data-preview]');
  const background = page.querySelector('[data-background]');
  const buttons = page.querySelectorAll('[data-uses], [data-downloads]');
  const models = JSON.parse(page.dataset.models);
  const [first] = models;

  const banner = {
    template: first.value,
    size: 'embed',
    title: first.label,
    subtitle: '',
    from: first.from,
    to: first.to,
    textColor: '#ffffff',
    align: 'center',
    // Behind the text, the gradient alone without one.
    image: '',
    // How dark the image is made, in percent, for the text to stay readable.
    shade: 45,
  };

  const xml = (text) => text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;').replaceAll("'", '&apos;');

  /** The largest size, up to `most`, at which `text` fits in the banner. */
  function sizeOf(text, most, weight) {
    const at100 = widthOf(text, { font: FONT, weight, size: 100 });
    const room = SIZES[banner.size].width * 0.86;
    return at100 > 0 ? Math.min(most, Math.floor((room / at100) * 100)) : most;
  }

  function drawing() {
    const { width, height } = SIZES[banner.size];
    const isCentered = banner.align === 'center';
    const titleSize = sizeOf(banner.title, height * 0.24, 800);
    const subtitleSize = sizeOf(banner.subtitle, height * 0.1, 400);
    const subtitle = banner.subtitle.trim();
    const titleY = height / 2 + titleSize * 0.35 - (subtitle ? subtitleSize * 0.8 : 0);
    const line = (text, y, size, weight) => `<text x="${isCentered ? width / 2 : width * 0.07}" y="${y}" text-anchor="${isCentered ? 'middle' : 'start'}" font-family="${FONT}" font-size="${size}" font-weight="${weight}" fill="${xml(banner.textColor)}">${xml(text)}</text>`;
    const ground = banner.image
      ? `<image href="${xml(banner.image)}" width="${width}" height="${height}" preserveAspectRatio="xMidYMid slice"/><rect width="${width}" height="${height}" fill="#000" opacity="${banner.shade / 100}"/>`
      : `<rect width="${width}" height="${height}" fill="url(#bg)"/>`;
    return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">`
      + `<defs><linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${xml(banner.from)}"/><stop offset="1" stop-color="${xml(banner.to)}"/></linearGradient></defs>`
      + ground
      + line(banner.title, titleY, titleSize, 800)
      + (subtitle ? line(subtitle, titleY + subtitleSize * 1.7, subtitleSize, 400) : '')
      + '</svg>';
  }

  function show() {
    showFields(page, banner);
    const { width, height } = SIZES[banner.size];
    preview.src = addressOf(drawing());
    preview.alt = [banner.title, banner.subtitle].filter(Boolean).join(' - ');
    page.querySelector('[data-dimensions]').textContent = `${width} × ${height} px`;
  }

  /** The title and the colors of the model; a title already the member's own stays. */
  function applyModel() {
    const model = models.find(({ value }) => value === banner.template);
    if (models.some(({ label }) => label === banner.title)) banner.title = model.label;
    banner.from = model.from;
    banner.to = model.to;
  }

  /** Has `use` do something with the image, the buttons waiting for it. */
  async function make(use) {
    for (const button of buttons) button.disabled = true;
    try {
      const { width, height } = SIZES[banner.size];
      await use(await painted(addressOf(drawing()), width, height));
    } catch {
      notices.error(page.dataset.failed);
    }
    for (const button of buttons) button.disabled = false;
  }

  bindFields(page, banner, (path) => {
    if (path === 'template') applyModel();
    show();
  });
  background.addEventListener('change', () => {
    banner.image = background.querySelector('img').getAttribute('src') ?? '';
    show();
  });
  page.querySelector('[data-downloads]').addEventListener('click', () => make(async (canvas) => download(await pngOf(canvas), `${banner.template}.png`)));
  page.querySelector('[data-uses]').addEventListener('click', () => make(async (canvas) => {
    await keepBanner(document.body.dataset.guild, canvas.toDataURL('image/png'));
    openPage(page.dataset.leadsTo);
  }));
  show();
});
