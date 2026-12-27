// The pictures of an announcement: a link, whose trouble with Discord is said
// before it is sent, or a file, which Kotbo hosts, dropped, pasted or picked. The
// ones already hosted are picked in their window or under their tab.
import { show } from 'kotbo/live-parts';
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { send } from 'kotbo/send';

const KINDS = ['image/png', 'image/jpeg', 'image/gif', 'image/webp'];
const MEGABYTE = 1024 * 1024;
const HOSTED = '/api/public/broadcast-media/';
onPage('[data-broadcast]', (page, signal) => {
  const said = JSON.parse(page.dataset.said);
  const { picture: heaviest } = JSON.parse(page.dataset.limits);
  const form = document.getElementById('announcement');
  const library = document.getElementById('bc-library');

  const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name]);
  const changed = () => form.dispatchEvent(new Event('input'));

  /** What Discord will make of a link: `ok`, `warning` or `error`, and why. */
  function judged(address) {
    if (address.startsWith('data:')) return ['error', said.cns_bc_img_data];
    let url;
    try {
      url = new URL(address);
    } catch {
      return ['error', said.cns_bc_img_url_bad];
    }
    const { protocol, hostname, searchParams, pathname } = url;
    if (protocol !== 'https:' && protocol !== 'http:') return ['error', filled(said.cns_bc_img_protocol, { protocol })];
    const isOfDiscord = /(^|\.)(cdn\.discordapp\.com|media\.discordapp\.net)$/.test(hostname);
    if (isOfDiscord && searchParams.has('ex') && searchParams.has('hm')) return ['error', said.cns_bc_img_signed];
    if (protocol === 'http:') return ['warning', said.cns_bc_img_http];
    return ['ok', pathname.includes(HOSTED) ? said.cns_bc_img_hosted : said.cns_bc_img_outside];
  }

  const contentOf = (file) => new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result.slice(reader.result.indexOf(',') + 1));
    reader.onerror = () => reject(Object.assign(new Error(file.name), { reason: said.cns_bc_img_unread }));
    reader.readAsDataURL(file);
  });

  function refusalOf({ type, size }) {
    if (!KINDS.includes(type)) return filled(said.cns_bc_unsupported_format, { type: type || said.cns_bc_unknown });
    return size > heaviest * MEGABYTE ? filled(said.cns_bc_img_heavy, { n: heaviest }) : '';
  }

  for (const part of form.querySelectorAll('[data-picture-field]')) {
    const address = part.querySelector('input[type="url"]');
    const picker = part.querySelector('input[type="file"]');
    const uploads = part.querySelector('[data-uploads]');
    const drop = part.querySelector('.bc-drop');
    const image = drop.querySelector('img');
    const about = part.querySelector('[data-picture-said]');
    let isLost = false;
    let shown = '';

    const draw = () => {
      const value = address.value.trim();
      if (value !== shown) {
        isLost = false;
        shown = value;
      }
      const [level, why] = value ? judged(value) : [];
      for (const badge of part.querySelectorAll('[data-level-is]')) badge.hidden = badge.dataset.levelIs !== level;
      address.setAttribute('aria-invalid', level === 'error');
      part.querySelector('[data-empties-picture]').hidden = !value;
      about.hidden = !why;
      about.textContent = why ?? '';
      about.dataset.level = level ?? '';
      const says = isLost ? 'lost' : level === 'error' ? 'error' : value ? '' : 'none';
      for (const words of drop.querySelectorAll('[data-drop-says]')) words.hidden = words.dataset.dropSays !== says;
      image.hidden = Boolean(says);
      if (says) image.removeAttribute('src');
      else if (image.getAttribute('src') !== value) image.src = value;
      drop.toggleAttribute('data-filled', Boolean(value));
    };

    const write = (value) => {
      address.value = value;
      changed();
    };

    const upload = async (file) => {
      if (!file || uploads.disabled) return;
      const refusal = refusalOf(file);
      if (refusal) {
        picker.value = '';
        return notices.error(refusal);
      }
      const label = uploads.querySelector('span');
      const { busy } = uploads.dataset;
      [label.textContent, uploads.dataset.busy] = [busy, label.textContent];
      uploads.disabled = true;
      try {
        const { url, fileName, size } = await send('POST', '/api/admin/broadcast/media', { fileName: file.name, mimeType: file.type, data: await contentOf(file) });
        write(url);
        notices.success(filled(said.cns_bc_image_hosted, { file: fileName, size: Math.round(size / 1024) }));
        // It is in the library too.
        show(location.href, { isAsked: false });
      } catch ({ reason }) {
        notices.error((typeof reason === 'string' && reason) || said.cns_bc_upload_failed);
      } finally {
        [label.textContent, uploads.dataset.busy] = [uploads.dataset.busy, label.textContent];
        uploads.disabled = false;
        picker.value = '';
      }
    };

    image.addEventListener('error', () => {
      if (!image.hasAttribute('src')) return;
      isLost = true;
      draw();
    });
    uploads.addEventListener('click', () => picker.click());
    picker.addEventListener('change', () => upload(picker.files[0]));
    part.querySelector('[data-empties-picture]').addEventListener('click', () => write(''));
    // A screenshot is pasted as a file, not as a link.
    address.addEventListener('paste', (event) => {
      const file = [...event.clipboardData.items].find(({ kind, type }) => kind === 'file' && type.startsWith('image/'))?.getAsFile();
      if (!file) return;
      event.preventDefault();
      upload(file);
    });
    for (const type of ['dragover', 'dragleave', 'drop']) {
      drop.addEventListener(type, (event) => {
        event.preventDefault();
        drop.toggleAttribute('data-over', type === 'dragover');
        if (type === 'drop') upload(event.dataTransfer.files[0]);
      });
    }
    const pick = () => address.value.trim() || picker.click();
    drop.addEventListener('click', pick);
    drop.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter' && event.key !== ' ') return;
      event.preventDefault();
      pick();
    });
    form.addEventListener('input', draw);
    draw();
  }

  // ── The pictures already hosted ─────────────────────────────────────────────
  let picksFor = 'imageUrl';

  function use(address, name) {
    form.elements[name].value = address;
    changed();
    notices.success(said.cns_bc_image_selected);
  }

  document.addEventListener('click', async ({ target }) => {
    const { opensLibrary, picksPicture, usesPicture, copiesAddress } = target.closest('button')?.dataset ?? {};
    if (opensLibrary) {
      picksFor = opensLibrary;
      const { titleImage, titleThumbnail } = document.getElementById('bc-library-list').dataset;
      library.querySelector('.modal__title').textContent = picksFor === 'imageUrl' ? titleImage : titleThumbnail;
      library.showModal();
    } else if (picksPicture) {
      library.close();
      use(picksPicture, picksFor);
    } else if (usesPicture) {
      use(usesPicture, 'imageUrl');
      document.querySelector('[data-shows-panels="tab"] a[href="?tab=compose"]').click();
    } else if (copiesAddress) {
      try {
        await navigator.clipboard.writeText(copiesAddress);
        notices.success(said.channel_links_link_copied);
      } catch {
        notices.error(said.cns_bc_copy_failed);
      }
    }
  }, { signal });
});
