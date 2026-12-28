// The home page of a server: how the member lays its blocks out, the layouts they keep,
// and the one a link shares. Its moves are made here; what is saved goes with the forms
// of the page, whose answers say how it went (`general/home/writes`).
import { notices } from 'kotbo/notices';
import { every, onPage } from 'kotbo/page';
import { fillNotes, keepNotes, tick } from './block_contents.js';
import { boardOf, nextSpan } from './board.js';
import { bringShared, download, followKeptLayouts, readKeptLayouts } from './kept_layouts.js';
import { followPointer } from './moves.js';
import { sent } from './sent_form.js';

onPage('[data-home]', (home, signal) => {
  const TEXTS = JSON.parse(home.dataset.says);
  const board = boardOf(home, signal);
  const dialog = (id) => document.getElementById(id);

  /** `items` as the layout of the member, or the usual one again. */
  function saves(items) {
    const form = document.getElementById('home-layout');
    form.elements.layout.value = items ? JSON.stringify(items) : '';
    return sent(form);
  }

  const ACTIONS = {
    'starts-layout': board.start,
    'starts-layout-empty': () => {
      board.start();
      dialog('home-library').showModal();
    },
    'cancels-layout': board.cancel,
    'saves-layout': async () => {
      if (await saves(board.whole())) board.stop();
    },
    'resets-layout': async () => {
      if (!await saves(null)) return;
      dialog('home-reset').close();
      if (board.isEditing()) board.stop();
      board.lay(null);
    },
    'exports-layout': () => {
      download('layout-courant.json', { name: TEXTS.home_my_layout, description: TEXTS.home_current_export, layout: board.visible() });
      notices.success(TEXTS.home_layout_exported);
    },
  };

  document.addEventListener('click', ({ target }) => {
    const button = target.closest('button');
    if (!button) return;
    const { does, moves, widens, hides, adds, laysOut, name, opens } = button.dataset;
    const id = button.closest('[data-block]')?.dataset.block;
    if (does) ACTIONS[does]?.();
    else if (moves) board.move(id, Number(moves));
    else if (widens) {
      board.resize(id, widens, nextSpan(board.itemOf(id)[widens]));
      board.drawOrSay();
    } else if (hides !== undefined) board.hide(id);
    else if (adds) {
      board.add(adds);
      dialog('home-library').close();
      notices.success(TEXTS.home_module_added);
    } else if (laysOut) {
      board.lay(JSON.parse(laysOut));
      dialog('home-presets').close();
      notices.success(TEXTS.home_template_applied.replace('{name}', () => name));
    } else if (opens === 'home-presets') readKeptLayouts();
  }, { signal });

  followKeptLayouts(board, TEXTS, signal);
  followPointer(board);
  keepNotes(board.grid);
  fillNotes(board.grid);
  tick(board.grid);
  every(1000, () => tick(board.grid), signal);
  board.bringAwaited();
  bringShared(board, signal);
});
