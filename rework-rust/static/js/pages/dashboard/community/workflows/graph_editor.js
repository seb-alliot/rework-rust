// The graph view: `WorkflowEditor.svelte`, `WorkflowNodeCard.svelte`,
// `ConnectPicker.svelte` and `WorkflowMessageModal.svelte`. The canvas the
// dashboard took from a library (pan, zoom, cards moved by hand, wires drawn
// from port to port) is drawn here: cards are placed in a layer moved and
// scaled as one, and the wires are an SVG under them.
import { validateGraph } from '../../../../shared/workflow/validate.js';
import { el, icon, text } from './dom.js';
import { addView } from './graph_editor/view.js';
import { addWires } from './graph_editor/wires.js';
import { addConfigFields } from './graph_editor/config_field.js';
import { addCards } from './graph_editor/cards.js';
import { addChanges } from './graph_editor/changes.js';
import { addSidePanel } from './graph_editor/side_panel.js';
import { addDialogs } from './graph_editor/dialogs.js';
import { addPalette } from './graph_editor/palette.js';
import { followPointer } from './graph_editor/pointer.js';

const MAX_HISTORY = 50;

/**
 * Draws the graph view in `host`. `onChange(graph, issues)` follows each
 * change. `readonly`, with `replaySteps` and `replayIndex`, shows a run.
 */
export function graphEditor(host, {
  graph,
  focusNodeId = null,
  readonly = false,
  replaySteps = null,
  replayIndex = -1,
  onSelectNode,
  onChange,
  say = () => {},
}) {
  // What the modules of `graph_editor/` share: the graph, its view, and what each can do.
  const editor = {};

  // ── State ──────────────────────────────────────────────────────────────
  editor.nodes = graph.nodes.map((node) => ({ id: node.id, type: node.type, position: { ...node.position }, config: { ...(node.config ?? {}) } }));
  editor.edges = graph.edges.map((edge) => ({ ...edge }));
  editor.selectedId = editor.nodes.some((node) => node.id === focusNodeId) ? focusNodeId : null;
  editor.selectedEdgeId = null;
  editor.issues = validateGraph(graph);
  editor.history = [];
  editor.search = '';
  editor.category = 'all';
  editor.view = { x: 0, y: 0, zoom: 1 };
  editor.replay = { steps: replaySteps, index: replayIndex };

  const toGraph = () => ({
    nodes: editor.nodes.map((node) => ({ id: node.id, type: node.type, position: { ...node.position }, config: node.config ?? {} })),
    edges: editor.edges.map((edge) => ({ id: edge.id, source: edge.source, sourceHandle: edge.sourceHandle ?? '', target: edge.target, targetHandle: edge.targetHandle ?? '' })),
  });

  const snapshot = () => ({
    nodes: editor.nodes.map((node) => ({ ...node, position: { ...node.position }, config: { ...node.config } })),
    edges: editor.edges.map((edge) => ({ ...edge })),
  });

  /**
   * Every change goes through here: checks, history, the page told. `quiet`
   * while one types, so that the card one types in stays.
   */
  function revalidate({ quiet = false, keepHistory = false } = {}) {
    const current = toGraph();
    editor.issues = validateGraph(current);
    if (!keepHistory) editor.history = [...editor.history, snapshot()].slice(-MAX_HISTORY);
    onChange?.(current, editor.issues);
    if (quiet) {
      editor.decorateErrors();
      editor.drawPanel();
      editor.drawEdges();
    } else {
      draw();
    }
  }

  // ── Frame ──────────────────────────────────────────────────────────────
  const canvas = el('div', { class: 'wf-canvas', role: 'region', 'aria-label': text.wf_canvas_label, tabindex: 0 });
  const layer = el('div', { class: 'wf-canvas__layer' });
  const wires = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  wires.setAttribute('class', 'wf-canvas__wires');
  const cards = el('div', { class: 'wf-canvas__cards' });
  layer.append(wires, cards);
  const controls = el('div', { class: 'wf-canvas__controls' },
    el('button', { type: 'button', 'aria-label': '+', title: '+', onclick: () => editor.zoomBy(1.2) }, icon('zoom-in', 14)),
    el('button', { type: 'button', 'aria-label': '−', title: '−', onclick: () => editor.zoomBy(1 / 1.2) }, icon('zoom-out', 14)),
    el('button', { type: 'button', 'aria-label': 'fit', title: 'fit', onclick: () => editor.fitView() }, icon('maximize-2', 14)),
  );
  canvas.append(layer, controls);

  const toolbar = el('div', { class: 'wf-graph__toolbar' });
  const palette = el('aside', { class: 'wf-graph__palette' });
  const panel = el('aside', { class: 'wf-graph__panel' });
  const row = el('div', { class: 'wf-graph__row' }, !readonly && palette, canvas, !readonly && panel);
  host.replaceChildren(el('div', { class: `wf-graph${readonly ? ' wf-graph--readonly' : ''}` }, !readonly && toolbar, row));

  Object.assign(editor, {
    host, readonly, onSelectNode, say, toGraph, revalidate, canvas, layer, wires, cards,
    toolbar, palette, panel, draw,
  });
  addView(editor);
  addWires(editor);
  addConfigFields(editor);
  addCards(editor);
  addChanges(editor);
  addSidePanel(editor);
  addDialogs(editor);
  addPalette(editor);
  followPointer(editor);

  // ── Drawing ────────────────────────────────────────────────────────────
  function draw() {
    editor.drawCards();
    editor.drawEdges();
    editor.drawPanel();
    editor.drawToolbar();
  }

  editor.drawPalette();
  editor.history = [snapshot()];
  draw();
  editor.applyView();
  // Measured once laid out: the cards' sizes decide the framing.
  requestAnimationFrame(() => {
    editor.fitView(editor.selectedId);
    editor.drawEdges();
  });

  return {
    destroy() {
      removeEventListener('keydown', editor.onKey);
      host.replaceChildren();
    },
    /** The replay moved to another step. */
    showStep(index, focus = null) {
      editor.replay = { ...editor.replay, index };
      editor.drawCards();
      editor.drawEdges();
      if (focus) editor.fitView(focus);
    },
  };
}
