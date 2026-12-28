// The site's library of images, as `AssetPicker.svelte`: send some (button or
// drop), pick one already there, remove one. The server encodes them as WebP,
// their metadata removed.
import { onPage } from 'kotbo/page';
import { deleteSiteAsset, fetchSiteAssets, uploadSiteAsset } from './site_api.js';
import { cloned } from './dom.js';
import { toast } from './notices.js';
import { m, siteErrorMessage } from './texts.js';

/** Opens the library; `picked(asset)` once an image is chosen or sent alone. */
export let openAssetPicker;

onPage('#spe-assets', (dialog) => {
  const drop = dialog.querySelector('[data-assets-drop]');
  const input = drop.querySelector('input[type="file"]');
  const sends = drop.querySelector('[data-assets-sends]');
  const list = dialog.querySelector('[data-assets-list]');
  const empty = dialog.querySelector('[data-assets-empty]');

  let assets = [];
  let loading = false;
  let canDelete = false;
  let onPick = null;

  const formatSize = (bytes) => (bytes > 1024 * 1024 ? m.cns_megabytes({ n: (bytes / 1024 / 1024).toFixed(1) }) : m.cns_kilobytes({ n: Math.round(bytes / 1024) }));

  function pick(asset) {
    onPick?.(asset);
    dialog.close();
  }

  function draw() {
    empty.hidden = loading || assets.length > 0;
    list.hidden = assets.length === 0;
    list.replaceChildren(...assets.map((asset) => {
      const row = cloned(dialog.querySelector('[data-assets-row]'));
      const size = asset.width && asset.height ? `${asset.width}×${asset.height} · ` : '';
      row.querySelector('img').src = asset.url;
      row.querySelector('.asset-meta').textContent = `${size}${formatSize(asset.sizeBytes)}`;
      row.querySelector('.asset-tile').addEventListener('click', () => pick(asset));
      const removes = row.querySelector('.asset-remove');
      if (canDelete) removes.addEventListener('click', () => remove(asset));
      else removes.remove();
      return row;
    }));
  }

  async function load() {
    loading = true;
    draw();
    try {
      assets = (await fetchSiteAssets()).assets;
    } catch {
      toast.error(m.ste_assets_load_error());
    } finally {
      loading = false;
      draw();
    }
  }

  async function upload(files) {
    const images = [...files].filter((file) => file.type.startsWith('image/'));
    if (images.length === 0) return;
    sends.disabled = true;
    try {
      for (const file of images) {
        const asset = await uploadSiteAsset(file);
        assets = [asset, ...assets.filter((each) => each.id !== asset.id)];
        draw();
        if (images.length === 1) pick(asset);
      }
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    } finally {
      sends.disabled = false;
    }
  }

  async function remove(asset) {
    try {
      await deleteSiteAsset(asset.id);
      assets = assets.filter((each) => each.id !== asset.id);
      draw();
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    }
  }

  drop.addEventListener('dragover', (event) => {
    event.preventDefault();
    drop.classList.add('is-dragging');
  });
  drop.addEventListener('dragleave', () => drop.classList.remove('is-dragging'));
  drop.addEventListener('drop', (event) => {
    event.preventDefault();
    drop.classList.remove('is-dragging');
    if (event.dataTransfer?.files) upload(event.dataTransfer.files);
  });
  sends.addEventListener('click', () => input.click());
  dialog.querySelector('[data-assets-first]').addEventListener('click', () => input.click());
  input.addEventListener('change', () => {
    if (input.files) upload(input.files);
    input.value = '';
  });

  openAssetPicker = ({ mayDelete = false, picked }) => {
    canDelete = mayDelete;
    onPick = picked;
    dialog.showModal();
    load();
  };
});
