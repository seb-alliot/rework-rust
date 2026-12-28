// What the Svelte editor said by a toast or asked in a confirmation window:
// a line that fades at the foot of the editor, and the page's own `<dialog>`.
import { notices } from 'kotbo/notices';

let fading = null;

function say(text, tone) {
  const line = document.querySelector('[data-editor] [data-notice], dialog [data-notice]');
  // What was still being saved when the page was left.
  if (!line) return notices[tone](text);
  clearTimeout(fading);
  // An open window is above the page: the line goes in the last one opened.
  ([...document.querySelectorAll('dialog[open]')].at(-1) ?? document.querySelector('[data-editor] [data-shown]')).append(line);
  line.textContent = text;
  line.dataset.tone = tone;
  line.setAttribute('role', tone === 'error' ? 'alert' : 'status');
  line.hidden = false;
  fading = setTimeout(() => (line.hidden = true), tone === 'error' ? 7000 : 4000);
}

export const toast = {
  success: (text) => say(text, 'success'),
  error: (text) => say(text, 'error'),
  info: (text) => say(text, 'info'),
};

export const confirmDialog = {
  /** Resolves to whether the member confirmed. */
  ask({ title, description, confirmLabel, variant }) {
    const asking = document.getElementById('spe-confirm');
    asking.querySelector('.modal__title').textContent = title;
    asking.querySelector('[data-confirm-description]').textContent = description;
    const confirms = asking.querySelector('[data-confirm-yes]');
    confirms.textContent = confirmLabel;
    confirms.className = `btn btn-${variant === 'danger' ? 'danger' : 'primary'} btn-md`;
    confirms.onclick = () => asking.close('yes');
    asking.returnValue = '';
    asking.showModal();
    return new Promise((resolve) => {
      asking.addEventListener('close', () => resolve(asking.returnValue === 'yes'), { once: true });
    });
  },
};
