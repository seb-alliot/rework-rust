// The toolbar, and the blocks to drag or click.
import { el, fill, icon, text } from '../dom.js';
import { OFFERED_NODE_CATALOG, CATEGORIES, CATEGORY_LABELS, CATEGORY_ICONS, ANIMATED_EDGE_NODE_LIMIT } from './block_choices.js';

const MOD_KEY = /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘' : 'Ctrl';

export function addPalette(editor) {
  const undoButton = el('button', { type: 'button', class: 'wf-tool', title: fill(text.wf_undo_title, { mod: MOD_KEY }), onclick: editor.undo }, icon('arrow-left', 14), el('span', {}, text.wf_undo));
  const staticNotice = el('span', { class: 'wf-tool wf-tool--note', title: fill(text.wf_edges_static_hint, { n: ANIMATED_EDGE_NODE_LIMIT }) }, icon('info', 12), el('span', {}, text.wf_edges_static));
  const filters = el('div', { class: 'wf-graph__filters' });
  const searchInput = el('input', { type: 'text', class: 'input input--sm', placeholder: text.wf_search_block, 'aria-label': text.wf_search_block });
  searchInput.addEventListener('input', () => {
    editor.search = searchInput.value;
    drawPalette();
  });

  function drawToolbar() {
    if (editor.readonly) return;
    undoButton.disabled = editor.history.length < 2;
    staticNotice.hidden = editor.nodes.length <= ANIMATED_EDGE_NODE_LIMIT;
    const labels = CATEGORY_LABELS();
    filters.replaceChildren(
      el('button', { type: 'button', class: `wf-tab${editor.category === 'all' ? ' is-on' : ''}`, onclick: () => { editor.category = 'all'; drawToolbar(); drawPalette(); } }, text.wf_filter_all_blocks),
      ...CATEGORIES.map((each) => el('button', { type: 'button', class: `wf-tab${editor.category === each ? ' is-on' : ''}`, onclick: () => { editor.category = each; drawToolbar(); drawPalette(); } },
        icon(CATEGORY_ICONS[each], 11), el('span', {}, labels[each]))),
    );
  }

  if (!editor.readonly) {
    editor.toolbar.append(
      el('div', { class: 'wf-graph__tools' },
        el('button', { type: 'button', class: 'wf-tool wf-tool--templates', onclick: editor.templatePicker }, icon('sparkles', 14), el('span', {}, text.wf_templates_button)),
        undoButton,
        el('button', { type: 'button', class: 'wf-tool', title: text.wf_rearrange_title, onclick: editor.rearrange }, icon('grid', 14), el('span', {}, text.wf_rearrange)),
        staticNotice,
        filters),
      el('label', { class: 'wf-search wf-graph__search' }, icon('search', 13), searchInput),
    );
  }

  function drawPalette() {
    if (editor.readonly) return;
    const needle = editor.search.trim().toLowerCase();
    const shown = OFFERED_NODE_CATALOG.filter((def) => (editor.category === 'all' || def.category === editor.category)
      && (!needle || def.label.toLowerCase().includes(needle) || def.description.toLowerCase().includes(needle) || def.type.toLowerCase().includes(needle)));
    editor.palette.replaceChildren(
      el('div', {}, el('h3', { class: 'wf-label' }, text.wf_palette), el('p', { class: 'wf-small wf-quiet' }, text.wf_palette_hint)),
      shown.length === 0
        ? el('p', { class: 'wf-quiet wf-graph__none' }, text.wf_no_block_found)
        : el('div', { class: 'wf-graph__blocks' }, shown.map((def) => {
          // The wrapper carries the drag only: the button adds on click.
          const wrapper = el('div', { draggable: 'true', role: 'presentation' },
            el('button', { type: 'button', class: 'wf-block', title: def.description, onclick: () => editor.addNodeAt(def.type) },
              el('span', { class: 'wf-block__icon' }, icon(CATEGORY_ICONS[def.category], 12)),
              el('span', { class: 'wf-block__label' }, def.label),
              icon('plus', 12, 'wf-block__plus')));
          wrapper.addEventListener('dragstart', (event) => {
            event.dataTransfer.setData('application/kotbo-node-type', def.type);
            event.dataTransfer.effectAllowed = 'copy';
          });
          return wrapper;
        })),
    );
  }

  Object.assign(editor, { drawToolbar, drawPalette });
}
