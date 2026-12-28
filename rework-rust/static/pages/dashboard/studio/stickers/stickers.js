// The maker of stickers, as `Stickers.svelte`: `components/studio/sticker.js` draws it,
// this makes a PNG of it, to download or for the server to have the bot add it.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { addressOf, base64Of, download, painted, pngOf, sendDrawn } from 'kotbo/studio-image-files';
import { STICKER_SIZE } from 'kotbo/studio-sticker-drawing';

/** Discord refuses a heavier one. */
const HEAVIEST = 512 * 1024;
const SHORTEST = 2;

onPage('[data-stickers]', (page) => {
  const said = JSON.parse(page.dataset.texts);
  const part = (name) => page.querySelector(`[data-${name}]`);
  const [name, tag, create, save] = ['sticker-name', 'sticker-tag', 'creates', 'downloads'].map(part);
  let drawing = { svg: '', isEmpty: true };
  let isBusy = false;

  function show() {
    const isNamed = [name, tag].every(({ value }) => value.trim().length >= SHORTEST);
    create.disabled = isBusy || drawing.isEmpty || !part('takes-more') || !isNamed;
    create.toggleAttribute('aria-busy', isBusy);
    save.disabled = isBusy || drawing.isEmpty;
  }

  /** Has `use` do something with the image, the buttons waiting for it. */
  async function make(use) {
    isBusy = true;
    show();
    try {
      const image = await pngOf(await painted(addressOf(drawing.svg), STICKER_SIZE, STICKER_SIZE));
      if (image.size > HEAVIEST) notices.error(said.too_heavy);
      else await use(image);
    } catch {
      notices.error(said.unrendered);
    }
    isBusy = false;
    show();
  }

  async function addToServer(image) {
    await sendDrawn(page, 'drawn_sticker', { name: name.value.trim(), tags: tag.value.trim(), data: await base64Of(image) });
  }

  page.addEventListener('studio:sticker', ({ detail }) => {
    drawing = detail;
    show();
  });
  for (const field of [name, tag]) field.addEventListener('input', show);
  create.addEventListener('click', () => make(addToServer));
  save.addEventListener('click', () => make((image) => download(image, `${name.value.trim() || 'sticker'}.png`)));
  show();
});
