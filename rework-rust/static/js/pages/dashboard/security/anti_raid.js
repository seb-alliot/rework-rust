// What the anti-raid shows as it is filled, beyond `settings_cards.js`:
//   <p data-age-warning>             shown while the age asked of an account is a
//                                    year or more
// The simulation of a quarantine, whose answer shows how many members it would
// touch, then the button that applies it; and the images dropped on Kotbo
// Vision, made smaller here, then sent one by one.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const MOST_SIDE = 1280;
const DAYS_IN_MONTH = 30;
const MOST_MONTHS = 120;
const MOST_DAYS = 3650;
const YEAR = 365;

function follow() {
  const value = document.getElementById('accountAgeMinValue');
  const unit = document.getElementById('accountAgeMinUnit');
  if (value && unit) {
    const inMonths = unit.value === 'MONTHS';
    value.max = String(inMonths ? MOST_MONTHS : MOST_DAYS);
    const days = Number(value.value) * (inMonths ? DAYS_IN_MONTH : 1);
    for (const warning of document.querySelectorAll('[data-age-warning]')) warning.hidden = !(days >= YEAR);
  }
}

document.addEventListener('input', follow);
document.addEventListener('change', follow);
follow();

// The simulation: how many the quarantine would touch.
for (const part of document.querySelectorAll('[data-quarantine]')) {
  const preview = part.querySelector('[data-preview]');
  const apply = part.querySelector('[data-applies]');
  part.addEventListener('kotbo:written', (event) => {
    if (event.target === apply) return;
    event.preventDefault();
    const count = String(event.detail.answer?.result?.targets?.length ?? 0);
    const counted = (text) => text.replaceAll('{count}', count);
    preview.textContent = counted(preview.dataset.preview);
    preview.hidden = false;
    apply.hidden = false;
    apply.disabled = count === '0';
    apply.dataset.confirms = `${counted(apply.dataset.confirmTitle)}\n\n${apply.dataset.confirmText}`;
  });
}

// Kotbo Vision: the print of an image resists its resizing.
function smaller(file, unreadable) {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(file);
    const image = new Image();
    image.onload = () => {
      const scale = Math.min(1, MOST_SIDE / Math.max(image.naturalWidth, image.naturalHeight));
      const canvas = document.createElement('canvas');
      canvas.width = Math.max(1, Math.round(image.naturalWidth * scale));
      canvas.height = Math.max(1, Math.round(image.naturalHeight * scale));
      canvas.getContext('2d')?.drawImage(image, 0, 0, canvas.width, canvas.height);
      URL.revokeObjectURL(url);
      resolve(canvas.toDataURL('image/jpeg', 0.92));
    };
    image.onerror = () => {
      URL.revokeObjectURL(url);
      reject(new Error(unreadable));
    };
    image.src = url;
  });
}

const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, key) => String(values[key] ?? ''));

async function upload(drop, files) {
  const { visionDrop: address, list, batch, uploading, summary, unreadable } = drop.dataset;
  const input = drop.querySelector('input');
  const images = [...(files ?? [])].filter((file) => file.type.startsWith('image/')).slice(0, Number(batch));
  if (!images.length || input.disabled) return;
  input.disabled = true;
  const title = drop.querySelector('.vision-drop__title');
  const total = { added: 0, variants: 0, duplicates: 0, refused: 0 };
  let done = 0;
  for (const file of images) {
    title.textContent = filled(uploading, { done, total: images.length });
    try {
      const data = await smaller(file, unreadable);
      const answer = await send('POST', address, { listId: JSON.parse(list), name: file.name, data });
      for (const key of Object.keys(total)) total[key] += Number(answer?.[key] ?? 0);
    } catch {
      total.refused += 1;
    }
    done += 1;
  }
  notices.success(filled(summary, total));
  location.reload();
}

for (const drop of document.querySelectorAll('[data-vision-drop]')) {
  const input = drop.querySelector('input');
  input.addEventListener('change', () => upload(drop, input.files));
  drop.addEventListener('dragover', (event) => {
    event.preventDefault();
    drop.classList.add('is-over');
  });
  drop.addEventListener('dragleave', () => drop.classList.remove('is-over'));
  drop.addEventListener('drop', (event) => {
    event.preventDefault();
    drop.classList.remove('is-over');
    upload(drop, event.dataTransfer?.files);
  });
}
