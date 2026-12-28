// Background images that don't come from the site's library, as
// `ImageSourcesModal.svelte`:
//  - `visuals`: backgrounds made from the server's icon, banner and colour
//    (kept among the site's images);
//  - `stock`: a search in a free image bank (CC0 and public domain, no credit
//    to show), the chosen one imported into the site.
import { onPage } from 'kotbo/page';
import { generateSiteVisuals, importStockImage, searchStockImages } from './site_api.js';
import { cloned, describe } from './dom.js';
import { toast } from './notices.js';
import { m, siteErrorMessage } from './texts.js';

const VISUAL_LABELS = {
  banner: () => m.ste_visual_banner(),
  glow: () => m.ste_visual_glow(),
  mesh: () => m.ste_visual_mesh(),
  pattern: () => m.ste_visual_pattern(),
  blur: () => m.ste_visual_blur(),
};

/** Opens on the server's visuals or on the image bank; `picked(url)` once one is chosen. */
export let openImageSources;

onPage('#spe-image-sources', (dialog) => {
  const title = dialog.querySelector('.modal__title');
  const own = dialog.querySelector('[data-source="visuals"]');
  const stock = dialog.querySelector('[data-source="stock"]');
  const form = stock.querySelector('form');

  let mode = null;
  let onPick = null;
  let visuals = [];
  let generating = false;
  let results = [];
  let searching = false;
  let searched = false;
  let importing = null;

  function pick(url) {
    onPick?.(url);
    dialog.close();
  }

  function found({ src, title: named = '', said, picks }) {
    const image = cloned(dialog.querySelector('[data-found-image]'));
    image.querySelector('img').src = src;
    image.querySelector('img').alt = named;
    image.querySelector('span').textContent = said;
    image.addEventListener('click', picks);
    return image;
  }

  function drawVisuals() {
    const isWaiting = generating && visuals.length === 0;
    own.querySelector('[data-generating]').hidden = !isWaiting;
    own.querySelector('[data-none]').hidden = isWaiting || visuals.length > 0;
    const grid = own.querySelector('[data-found]');
    grid.hidden = visuals.length === 0;
    grid.replaceChildren(...visuals.map((visual) => found({
      src: visual.url,
      said: VISUAL_LABELS[visual.kind]?.() ?? visual.kind,
      picks: () => pick(visual.url),
    })));
  }

  function drawStock() {
    form.querySelector('button').disabled = searching;
    stock.querySelector('[data-none]').hidden = !searched || results.length > 0;
    stock.querySelector('[data-found]').replaceChildren(...results.map((image) => {
      const isImported = importing === image.id;
      const item = found({
        src: image.thumb,
        title: image.title,
        said: isImported ? m.ste_stock_importing() : image.creator ?? image.title,
        picks: () => pickStock(image),
      });
      item.disabled = importing !== null;
      item.setAttribute('aria-busy', String(isImported));
      return item;
    }));
  }

  function draw() {
    const isStock = mode === 'stock';
    title.textContent = isStock ? m.ste_bg_stock() : m.ste_bg_server_visuals();
    describe(dialog, isStock ? m.ste_stock_desc() : m.ste_visuals_desc());
    stock.hidden = !isStock;
    own.hidden = isStock;
    if (isStock) drawStock();
    else drawVisuals();
  }

  async function generate() {
    generating = true;
    draw();
    try {
      visuals = (await generateSiteVisuals()).visuals;
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    } finally {
      generating = false;
      draw();
    }
  }

  async function search(event) {
    event.preventDefault();
    const query = form.querySelector('input').value.trim();
    if (!query) return;
    searching = true;
    draw();
    try {
      results = (await searchStockImages(query, 1)).images;
      searched = true;
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    } finally {
      searching = false;
      draw();
    }
  }

  async function pickStock(image) {
    importing = image.id;
    draw();
    try {
      const { asset } = await importStockImage(image.id);
      importing = null;
      pick(asset.url);
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    } finally {
      importing = null;
      if (dialog.open) draw();
    }
  }

  own.querySelector('[data-generates]').addEventListener('click', generate);
  form.addEventListener('submit', search);

  openImageSources = (opened, picked) => {
    mode = opened;
    onPick = picked;
    draw();
    dialog.showModal();
    if (mode === 'visuals' && visuals.length === 0 && !generating) generate();
  };
});
