// `components/studio/emoji_catalog.html`: the emoji picked is copied; an emoji of the
// server becomes the icon of the role chosen, which stays chosen once the list is redrawn.
import { notices } from 'kotbo/notices';
import { base64Of, painted, pngOf, sendDrawn } from 'kotbo/studio-image-files';

const SIDE = 256;
let roleId = '';

document.addEventListener('kotbo:picked', async ({ target, detail }) => {
  const said = target.closest('[data-emoji-catalog]')?.dataset.emojiCatalog;
  if (!said) return;
  await navigator.clipboard.writeText(detail.value);
  notices.success(said.replace('{emoji}', detail.value));
});

document.addEventListener('kotbo:leaves', () => { roleId = ''; });

const libraryOf = (element) => element.closest('[data-emoji-library]');

function showRole(library) {
  const role = library.querySelector('[data-role]');
  if (!role) return;
  role.value = roleId;
  for (const button of library.querySelectorAll('[data-puts-on-role]')) button.disabled = library.dataset.isSending !== undefined || !role.value || button.dataset.moves !== undefined;
}

document.addEventListener('change', ({ target }) => {
  if (!target.matches('[data-emoji-library] [data-role]')) return;
  roleId = target.value;
  showRole(libraryOf(target));
});

async function putOnRole(library, button) {
  const id = roleId;
  library.dataset.isSending = '';
  button.setAttribute('aria-busy', 'true');
  showRole(library);
  try {
    // Drawn from an image: the security policy lets the images of Discord be shown, not read.
    const image = await pngOf(await painted(button.dataset.putsOnRole.replace(/size=\d+/, `size=${SIDE}`), SIDE, SIDE));
    await sendDrawn(library, 'role_icon', { roleId: id, mimeType: image.type, data: await base64Of(image) });
  } catch {
    notices.error(JSON.parse(library.dataset.texts).unrendered);
  }
  delete library.dataset.isSending;
  button.removeAttribute('aria-busy');
  showRole(library);
}

document.addEventListener('click', async ({ target }) => {
  const library = libraryOf(target);
  if (!library) return;
  const copied = target.closest('[data-copies-text]');
  const put = target.closest('[data-puts-on-role]');
  if (copied) {
    await navigator.clipboard.writeText(copied.dataset.copiesText);
    notices.success(JSON.parse(library.dataset.texts).copied);
  } else if (put) putOnRole(library, put);
});

document.addEventListener('kotbo:added', ({ target }) => {
  const library = target.matches('[data-emoji-library]') ? target : target.querySelector('[data-emoji-library]');
  if (library) showRole(library);
});
