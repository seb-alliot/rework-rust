// Where the state of the drops and the preview sit: beside the form on a wide
// screen; on a narrow one, the state opens in a window and the preview ends the
// tab of its kind.
import { follow, root, shownTab, state, whenDrawn } from './form_state.js';

const wide = matchMedia('(min-width: 64rem)');
let status;
let preview;
let beside;
let inWindow;
let besideForm;

function place() {
  const shown = shownTab();
  const statusPlace = wide.matches ? beside : inWindow;
  if (status.parentElement !== statusPlace) statusPlace.append(status);
  if (wide.matches) inWindow.closest('dialog').close();

  preview.hidden = shown === 'global' || !state.announcement;
  if (preview.hidden) return;
  const previewPlace = wide.matches ? besideForm : document.querySelector(`#panel-${shown} [data-preview-place]`);
  if (preview.parentElement !== previewPlace) previewPlace.append(preview);
}

wide.addEventListener('change', () => { if (root?.isConnected) place(); });
whenDrawn(() => {
  status = document.getElementById('drops-status');
  preview = document.getElementById('drops-preview-fold');
  [beside, inWindow] = document.querySelectorAll('[data-status-place]');
  besideForm = document.querySelector('.drops__side [data-preview-place]');
  follow(place);
});
