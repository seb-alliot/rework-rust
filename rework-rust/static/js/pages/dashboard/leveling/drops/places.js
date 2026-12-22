// Where the state of the drops and the preview sit: beside the form on a wide
// screen; on a narrow one, the state opens in a window and the preview ends the
// tab of its kind.
import { follow, shownTab, state } from './form_state.js';

const wide = matchMedia('(min-width: 64rem)');
const status = document.getElementById('drops-status');
const preview = document.getElementById('drops-preview-fold');
const [beside, inWindow] = document.querySelectorAll('[data-status-place]');
const besideForm = document.querySelector('.drops__side [data-preview-place]');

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

wide.addEventListener('change', place);
follow(place);
