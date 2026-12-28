// Background images that don't come from the site's library, as
// `ImageSourcesModal.svelte`:
//  - `visuals`: backgrounds made from the server's icon, banner and colour
//    (kept among the site's images);
//  - `stock`: a search in a free image bank (CC0 and public domain, no credit
//    to show), the chosen one imported into the site.
import { onPage } from 'kotbo/page';
import { generateSiteVisuals, importStockImage, searchStockImages } from './site_api.js';
import { describe, h } from './dom.js';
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
  const body = dialog.querySelector('[data-image-sources-body]');

  let mode = null;
  let onPick = null;
  let visuals = [];
  let generating = false;
  let query = '';
  let results = [];
  let searching = false;
  let searched = false;
  let importing = null;

  function pick(url) {
    onPick?.(url);
    dialog.close();
  }

  function drawVisuals() {
    if (generating && visuals.length === 0) return [h('p', { class: 'spe-muted' }, m.ste_visuals_generating())];
    if (visuals.length === 0) {
      return [h('div', { class: 'empty-state' },
        h('p', { class: 'empty-state__title' }, m.ste_visuals_empty()),
        h('p', { class: 'empty-state__description' }, m.ste_visuals_empty_desc()),
        h('div', { class: 'empty-state__action' }, h('button', { class: 'btn btn-secondary btn-sm', type: 'button', onclick: generate }, m.common_retry())))];
    }
    return [h('div', { class: 'iso-grid' }, visuals.map((visual) => h('button', { class: 'iso-item', type: 'button', onclick: () => pick(visual.url) },
      h('img', { src: visual.url, alt: '', loading: 'lazy' }),
      h('span', {}, VISUAL_LABELS[visual.kind]?.() ?? visual.kind))))];
  }

  function drawStock() {
    const typed = h('input', { class: 'input iso-search__typed', type: 'search', value: query, placeholder: m.ste_stock_placeholder(), 'aria-label': m.ste_stock_placeholder(), autofocus: true, oninput: ({ currentTarget }) => (query = currentTarget.value) });
    const form = h('form', { class: 'iso-search', onsubmit: search }, typed,
      h('button', { class: 'btn btn-primary btn-sm', type: 'submit', disabled: searching }, m.ste_stock_search()));
    if (searched && results.length === 0) return [form, h('p', { class: 'spe-muted' }, m.ste_stock_none())];
    return [form, h('div', { class: 'iso-grid' }, results.map((image) => h('button', { class: 'iso-item', type: 'button', disabled: importing !== null, 'aria-busy': String(importing === image.id), onclick: () => pickStock(image) },
      h('img', { src: image.thumb, alt: image.title, loading: 'lazy', referrerpolicy: 'no-referrer' }),
      h('span', {}, importing === image.id ? m.ste_stock_importing() : image.creator ?? image.title))))];
  }

  function draw() {
    title.textContent = mode === 'stock' ? m.ste_bg_stock() : m.ste_bg_server_visuals();
    describe(dialog, mode === 'stock' ? m.ste_stock_desc() : m.ste_visuals_desc());
    body.replaceChildren(...(mode === 'stock' ? drawStock() : drawVisuals()));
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
    event?.preventDefault();
    if (!query.trim()) return;
    searching = true;
    draw();
    try {
      results = (await searchStockImages(query.trim(), 1)).images;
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

  openImageSources = (opened, picked) => {
    mode = opened;
    onPick = picked;
    draw();
    dialog.showModal();
    if (mode === 'visuals' && visuals.length === 0 && !generating) generate();
  };
});
