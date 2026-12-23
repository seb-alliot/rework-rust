// `forms/image_picker.html`, as `ImagePicker.svelte` and `imageImport.ts`: the
// image dropped or picked is made smaller and encoded again in the browser (PNG
// keeps transparency, which Discord loses on WebP; JPEG stays JPEG; WebP when
// the PNG is over 8 MB); a GIF is kept as it is, its animation with it.
import { notices } from 'kotbo/notices';

const LARGEST = 8 * 1024 * 1024;
const ACCEPTED = ['image/png', 'image/jpeg', 'image/gif', 'image/webp'];

const contentOf = (blob) => new Promise((resolve, reject) => {
  const reader = new FileReader();
  reader.onload = () => resolve(String(reader.result));
  reader.onerror = () => reject(reader.error);
  reader.readAsDataURL(blob);
});
const blobOf = (canvas, type, quality) => new Promise((resolve) => canvas.toBlob(resolve, type, quality));

async function imported(file, largestSide) {
  if (!ACCEPTED.includes(file.type)) return { error: 'unsupported' };
  if (file.type === 'image/gif') return file.size > LARGEST ? { error: 'tooLarge' } : { address: await contentOf(file) };
  try {
    const bitmap = await createImageBitmap(file);
    const scale = Math.min(1, largestSide / Math.max(bitmap.width, bitmap.height));
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(bitmap.width * scale));
    canvas.height = Math.max(1, Math.round(bitmap.height * scale));
    canvas.getContext('2d')?.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
    bitmap.close();
    let blob = file.type === 'image/jpeg' ? await blobOf(canvas, 'image/jpeg', 0.9) : await blobOf(canvas, 'image/png');
    if (blob && blob.size > LARGEST && file.type !== 'image/jpeg') blob = await blobOf(canvas, 'image/webp', 0.9);
    if (!blob) return { error: 'unreadable' };
    if (blob.size > LARGEST) return { error: 'tooLarge' };
    return { address: await contentOf(blob) };
  } catch {
    return { error: 'unreadable' };
  }
}

for (const part of document.querySelectorAll('[data-image-picker]')) {
  const field = part.querySelector('[data-picked]');
  const file = part.querySelector('[type="file"]');
  const link = part.querySelector('[data-link]');
  const drop = part.querySelector('.image-picker__drop');
  const image = drop.querySelector('img');
  const empty = drop.querySelector('.image-picker__empty');
  const pick = part.querySelector('[data-picks]');
  const remove = part.querySelector('[data-removes]');
  const showsLink = part.querySelector('[data-shows-link]');
  // A banner is shown wide: it keeps more pixels than an avatar.
  const largestSide = part.dataset.shape === 'banner' ? 1920 : 1024;

  const show = () => {
    const value = field.value;
    image.hidden = !value;
    empty.hidden = Boolean(value);
    if (value) image.src = value;
    else image.removeAttribute('src');
    remove.hidden = !value;
  };
  const set = (value, { keepsLink = false } = {}) => {
    field.value = value;
    if (!keepsLink) {
      link.hidden = !value.startsWith('http');
      link.value = value.startsWith('http') ? value : '';
      showsLink.setAttribute('aria-expanded', String(!link.hidden));
    }
    show();
    field.dispatchEvent(new Event('change', { bubbles: true }));
  };
  const take = async (picked) => {
    if (!picked) return;
    pick.disabled = true;
    const result = await imported(picked, largestSide);
    pick.disabled = false;
    if (result.error) return notices.error(part.dataset[result.error]);
    set(result.address);
  };

  pick.addEventListener('click', () => file.click());
  file.addEventListener('change', () => {
    void take(file.files?.[0]);
    // The same file can then be picked again.
    file.value = '';
  });
  showsLink.addEventListener('click', () => {
    link.hidden = !link.hidden;
    showsLink.setAttribute('aria-expanded', String(!link.hidden));
    if (!link.hidden) link.focus();
  });
  link.addEventListener('input', () => set(link.value.trim(), { keepsLink: true }));
  remove.addEventListener('click', () => set(''));
  drop.addEventListener('dragover', (event) => { event.preventDefault(); drop.classList.add('image-picker__drop--over'); });
  drop.addEventListener('dragleave', () => drop.classList.remove('image-picker__drop--over'));
  drop.addEventListener('drop', (event) => {
    event.preventDefault();
    drop.classList.remove('image-picker__drop--over');
    void take(event.dataTransfer?.files?.[0]);
  });

  if (field.value.startsWith('http')) {
    link.hidden = false;
    link.value = field.value;
    showsLink.setAttribute('aria-expanded', 'true');
  }
}
