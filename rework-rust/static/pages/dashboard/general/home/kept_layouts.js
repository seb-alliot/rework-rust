// The layouts the member keeps, in the dialog of the home page, and the one a link shares
// (`?importPreset={token}`). The forms of the dialog send them, their answers say how it
// went (`general/home/writes`).
import { notices } from 'kotbo/notices';
import { saveFile } from 'kotbo/save-file';
import { sent } from './sent_form.js';

const kept = () => document.getElementById('home-kept');

export const download = (name, content) => saveFile(name, JSON.stringify(content, null, 2), 'application/json');

/** What the forms and the buttons of the dialog do beside what they send. `texts`: what
 * is said here. */
export function followKeptLayouts(board, texts, signal) {
  const dialog = document.getElementById('home-presets');

  /** Once the server did what the button of a kept layout asks. */
  const PRESET_ACTIONS = {
    async apply(id, items) {
      await board.lay(items);
      // It is saved already: « Annuler » comes back to it.
      if (board.isEditing()) board.remember();
      dialog.close();
    },
    /** Opened by anyone on their own server: `/` leads each to theirs. */
    async share(id) {
      const { shareToken } = kept().querySelector(`[data-id="${CSS.escape(id)}"]`).dataset;
      try {
        await navigator.clipboard.writeText(`${location.origin}/?importPreset=${shareToken}`);
        notices.success(texts.home_link_copied);
      } catch {
        notices.error(texts.home_share_error);
      }
    },
  };
  /** The button that sent the form of the kept layouts, with its layout. */
  let pressed;
  document.getElementById('home-presets-change').addEventListener('htmx:afterRequest', ({ detail }) => {
    if (detail.successful) PRESET_ACTIONS[pressed?.does]?.(pressed.id, pressed.items);
  });

  function exports({ name, description, layout }) {
    download(`preset-${name.replace(/\s+/g, '-').toLowerCase()}.json`, { name, description, layout: JSON.parse(layout) });
    notices.success(texts.home_preset_exported);
  }

  dialog.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-preset-does]');
    if (!button) return;
    const { presetDoes } = button.dataset;
    const row = button.closest('[data-id]').dataset;
    if (presetDoes === 'export') exports(row);
    else pressed = { does: presetDoes, id: row.id, items: JSON.parse(row.layout) };
  });

  // Not read: the list says there is nothing.
  for (const type of ['htmx:responseError', 'htmx:sendError']) {
    dialog.addEventListener(type, (event) => {
      if (event.target !== kept()) return;
      event.stopPropagation();
      const none = kept().querySelector('[data-no-layout]');
      if (none) none.hidden = false;
    });
  }

  /** Fills in what `form` keeps, or says why there is nothing to send. */
  function fillKept(form) {
    if (!form.elements.name.value.trim()) {
      notices.error(texts.home_name_required);
      return false;
    }
    form.elements.layout.value = JSON.stringify(board.visible());
    return true;
  }

  /** The same from the JSON pasted in it. */
  function fillImported(form) {
    const written = form.querySelector('[data-written]').value.trim();
    if (!written) return false;
    let imported;
    try {
      imported = JSON.parse(written);
    } catch {
      notices.error(texts.home_json_import_error);
      return false;
    }
    if (!imported?.name || !Array.isArray(imported.layout)) {
      notices.error(texts.home_invalid_format);
      return false;
    }
    form.elements.name.value = imported.name;
    form.elements.description.value = imported.description || texts.home_imported_label;
    form.elements.layout.value = JSON.stringify(imported.layout);
    return true;
  }

  // Before htmx hears of it: it sends what is filled in here.
  document.addEventListener('submit', (event) => {
    const { keepsLayout, importsLayout } = event.target.dataset;
    if (keepsLayout === undefined && importsLayout === undefined) return;
    if (keepsLayout !== undefined ? fillKept(event.target) : fillImported(event.target)) return;
    event.preventDefault();
    event.stopPropagation();
  }, { capture: true, signal });
  for (const form of dialog.querySelectorAll('[data-keeps-layout], [data-imports-layout]')) {
    form.addEventListener('htmx:afterRequest', ({ detail }) => { if (detail.successful) form.reset(); });
  }
}

/** The list is asked for each time its dialog opens. */
export const readKeptLayouts = () => window.htmx.trigger(kept(), 'kotbo:opened');

/** Keeps the layout of a link among the member's own, and shows it: it is theirs once
 * they save it. */
async function importShared(form, board) {
  // Said to nobody when it fails: the page is there all the same.
  for (const type of ['htmx:responseError', 'htmx:sendError']) form.addEventListener(type, (event) => event.stopPropagation());
  if (await sent(form)) {
    const items = JSON.parse(kept().querySelector('[data-layout]')?.dataset.layout ?? 'null');
    if (Array.isArray(items)) await board.lay(items);
  } else console.warn('Failed to import preset from URL');
}

export function bringShared(board, signal) {
  const forget = () => {
    if (new URLSearchParams(location.search).has('importPreset')) history.replaceState(history.state, '', location.pathname);
  };
  const form = document.getElementById('home-shared');
  const bring = () => importShared(form, board).finally(forget);
  if (!form) forget();
  else if (document.readyState === 'complete') bring();
  // Not sooner: htmx reads the forms of the page once it is there.
  else addEventListener('load', bring, { once: true, signal });
}
