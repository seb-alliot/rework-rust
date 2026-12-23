// What the Svelte editor said by a toast or asked in a confirmation window:
// a line that fades at the foot of the editor, and the page's own `<dialog>`.
const line = document.querySelector('[data-notice]');
const home = line.parentElement;
const asking = document.getElementById('spe-confirm');
let fading = null;

function say(text, tone) {
  clearTimeout(fading);
  // An open window is above the page: the line goes in the last one opened.
  ([...document.querySelectorAll('dialog[open]')].at(-1) ?? home).append(line);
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
    asking.querySelector('.modal__title').textContent = title;
    asking.querySelector('[data-confirm-description]').textContent = description;
    const confirms = asking.querySelector('[data-confirm-yes]');
    confirms.textContent = confirmLabel;
    confirms.className = `btn btn-${variant === 'danger' ? 'danger' : 'primary'} btn-md`;
    asking.returnValue = '';
    asking.showModal();
    return new Promise((resolve) => {
      asking.addEventListener('close', () => resolve(asking.returnValue === 'yes'), { once: true });
    });
  },
};

asking.querySelector('[data-confirm-yes]').addEventListener('click', () => asking.close('yes'));
