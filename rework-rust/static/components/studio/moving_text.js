// `components/studio/moving_text.html`. Drawn a moment after the last change: a GIF for
// each key would hold the typing back.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { bindFields, showFields } from 'kotbo/studio-bound-fields';
import { cleanName } from 'kotbo/studio-emoji-row-drawing';
import { base64Of, contentOf, download } from 'kotbo/studio-image-files';
import { movingTextGif } from 'kotbo/studio-moving-text-drawing';

const WAIT = 300;

function start(root) {
  const said = JSON.parse(root.dataset.texts);
  const shown = root.querySelector('[data-shown]');
  const create = root.querySelector('[data-creates]');
  const save = root.querySelector('[data-downloads]');
  const state = { text: 'GG !', name: 'defile', color: '#ffffff', background: '#4f46e5', speed: 10 };
  let file = null;
  let isBusy = false;
  let timer;

  function showButtons() {
    create.disabled = isBusy || !file;
    create.toggleAttribute('aria-busy', isBusy);
    save.disabled = !file;
  }

  async function draw() {
    try {
      const drawn = new Blob([movingTextGif(state)], { type: 'image/gif' });
      shown.src = await contentOf(drawn);
      shown.alt = state.text;
      shown.hidden = false;
      file = drawn;
      showButtons();
    } catch {
      notices.error(said.unrendered);
    }
  }

  function changed() {
    showFields(root, state);
    clearTimeout(timer);
    file = null;
    showButtons();
    if (state.text.trim()) timer = setTimeout(draw, WAIT);
    else shown.hidden = true;
  }

  create.lastElementChild.textContent = create.dataset.creates.replace('{count}', 1);
  create.addEventListener('click', async () => {
    isBusy = true;
    showButtons();
    try {
      await send('POST', root.dataset.movingText, { name: cleanName(state.name).slice(0, 32), mimeType: file.type, data: await base64Of(file) });
      notices.success(said.created.replace('{count}', 1));
    } catch ({ reason }) {
      notices.error(typeof reason === 'string' ? reason : said.failed);
    }
    isBusy = false;
    showButtons();
  });
  save.addEventListener('click', () => download(file, `${cleanName(state.name).slice(0, 32) || 'defile'}.gif`));
  bindFields(root, state, changed);
  changed();
}

document.querySelectorAll('[data-moving-text]').forEach(start);
document.addEventListener('kotbo:added', ({ target }) => {
  const root = target.matches('[data-moving-text]') ? target : target.querySelector('[data-moving-text]');
  if (root) start(root);
});
