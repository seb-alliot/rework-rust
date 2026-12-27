// The graph view: `WorkflowEditor.svelte`, `WorkflowNodeCard.svelte`,
// `ConnectPicker.svelte` and `WorkflowMessageModal.svelte`. The canvas the
// dashboard took from a library (pan, zoom, cards moved by hand, wires drawn
// from port to port) is drawn here: cards are placed in a layer moved and
// scaled as one, and the wires are an SVG under them.
import {
  NODE_CATALOG,
  getNodeDef,
  isNodeAvailable,
  resolveNodeInputs,
  resolveNodeOutputs,
} from '../../../../shared/workflow/catalog.js';
import { asks } from 'kotbo/notices';
import { asChannels } from 'kotbo/server-channels';
import { PORT_COLORS, canConnect } from '../../../../shared/workflow/types.js';
import { isModulePaused } from '../../../../shared/workflow/modules.js';
import { layoutGraph, placeNewNode } from '../../../../shared/workflow/layout.js';
import { validateGraph } from '../../../../shared/workflow/validate.js';
import { WORKFLOW_TEMPLATES } from './graph_templates.js';
import { bare, editing, el, fill, icon, text } from './dom.js';
import { channelFilterField, roleFilterField } from './fields.js';
import { issueText } from './issue_text.js';

/** `OFFERED_NODE_CATALOG`: none of a paused module. */
const OFFERED_NODE_CATALOG = NODE_CATALOG.filter((def) => isNodeAvailable(def.type, isModulePaused));

const CATEGORIES = ['trigger', 'flow', 'action', 'data', 'logic'];
const CATEGORY_LABELS = () => ({
  trigger: text.wf_palette_trigger,
  flow: text.wf_palette_flow,
  action: text.wf_palette_action,
  data: text.wf_palette_data,
  logic: text.wf_palette_logic,
});
const CATEGORY_ICONS = { trigger: 'sparkles', flow: 'git-branch', action: 'send', data: 'grid', logic: 'code' };
const CATEGORY_ACCENT = { trigger: '#ef4444', flow: '#eab308', action: '#10b981', data: '#0ea5e9', logic: '#a855f7' };

/** Past this many cards, the execution wires stop moving: each one repaints. */
const ANIMATED_EDGE_NODE_LIMIT = 20;
const MAX_HISTORY = 50;
const MIN_ZOOM = 0.5;
const MAX_ZOOM = 2;
const MOD_KEY = /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘' : 'Ctrl';

let nextId = 0;

function edgeId(link) {
  return `xy-edge__${link.source}${link.sourceHandle}-${link.target}${link.targetHandle}`;
}

/** A bezier from an output (right) to an input (left), as the library drew it. */
function wirePath(from, to) {
  const reach = Math.max(Math.abs(to.x - from.x) * 0.5, 40);
  return `M ${from.x},${from.y} C ${from.x + reach},${from.y} ${to.x - reach},${to.y} ${to.x},${to.y}`;
}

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
  // ── State ──────────────────────────────────────────────────────────────
  let nodes = graph.nodes.map((node) => ({ id: node.id, type: node.type, position: { ...node.position }, config: { ...(node.config ?? {}) } }));
  let edges = graph.edges.map((edge) => ({ ...edge }));
  let selectedId = nodes.some((node) => node.id === focusNodeId) ? focusNodeId : null;
  let selectedEdgeId = null;
  let issues = validateGraph(graph);
  let history = [];
  let search = '';
  let category = 'all';
  let view = { x: 0, y: 0, zoom: 1 };
  let replay = { steps: replaySteps, index: replayIndex };

  const toGraph = () => ({
    nodes: nodes.map((node) => ({ id: node.id, type: node.type, position: { ...node.position }, config: node.config ?? {} })),
    edges: edges.map((edge) => ({ id: edge.id, source: edge.source, sourceHandle: edge.sourceHandle ?? '', target: edge.target, targetHandle: edge.targetHandle ?? '' })),
  });

  const snapshot = () => ({
    nodes: nodes.map((node) => ({ ...node, position: { ...node.position }, config: { ...node.config } })),
    edges: edges.map((edge) => ({ ...edge })),
  });

  /**
   * Every change goes through here: checks, history, the page told. `quiet`
   * while one types, so that the card one types in stays.
   */
  function revalidate({ quiet = false, keepHistory = false } = {}) {
    const current = toGraph();
    issues = validateGraph(current);
    if (!keepHistory) history = [...history, snapshot()].slice(-MAX_HISTORY);
    onChange?.(current, issues);
    if (quiet) {
      decorateErrors();
      drawPanel();
      drawEdges();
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
    el('button', { type: 'button', 'aria-label': '+', title: '+', onclick: () => zoomBy(1.2) }, icon('zoom-in', 14)),
    el('button', { type: 'button', 'aria-label': '−', title: '−', onclick: () => zoomBy(1 / 1.2) }, icon('zoom-out', 14)),
    el('button', { type: 'button', 'aria-label': 'fit', title: 'fit', onclick: () => fitView() }, icon('maximize-2', 14)),
  );
  canvas.append(layer, controls);

  const toolbar = el('div', { class: 'wf-graph__toolbar' });
  const palette = el('aside', { class: 'wf-graph__palette' });
  const panel = el('aside', { class: 'wf-graph__panel' });
  const row = el('div', { class: 'wf-graph__row' }, !readonly && palette, canvas, !readonly && panel);
  host.replaceChildren(el('div', { class: `wf-graph${readonly ? ' wf-graph--readonly' : ''}` }, !readonly && toolbar, row));

  function applyView() {
    layer.style.transform = `translate(${view.x}px, ${view.y}px) scale(${view.zoom})`;
    canvas.style.setProperty('--grid-size', `${18 * view.zoom}px`);
    canvas.style.setProperty('--grid-x', `${view.x}px`);
    canvas.style.setProperty('--grid-y', `${view.y}px`);
  }

  /** A point of the screen, in the graph's coordinates. */
  function toFlow(clientX, clientY) {
    const box = canvas.getBoundingClientRect();
    return { x: (clientX - box.left - view.x) / view.zoom, y: (clientY - box.top - view.y) / view.zoom };
  }

  function zoomBy(factor, clientX, clientY) {
    const box = canvas.getBoundingClientRect();
    const px = clientX ?? box.left + box.width / 2;
    const py = clientY ?? box.top + box.height / 2;
    const zoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, view.zoom * factor));
    const ratio = zoom / view.zoom;
    view = { zoom, x: px - box.left - (px - box.left - view.x) * ratio, y: py - box.top - (py - box.top - view.y) * ratio };
    applyView();
  }

  /** The whole graph in sight, or a single card (`only`) at most at 100 %. */
  function fitView(only = null) {
    const box = canvas.getBoundingClientRect();
    const shown = [...cards.children].filter((card) => !only || card.dataset.node === only);
    if (shown.length === 0 || box.width === 0) {
      view = { x: 0, y: 0, zoom: 1 };
      applyView();
      return;
    }
    let left = Infinity; let top = Infinity; let right = -Infinity; let bottom = -Infinity;
    for (const card of shown) {
      const node = nodes.find((each) => each.id === card.dataset.node);
      if (!node) continue;
      left = Math.min(left, node.position.x);
      top = Math.min(top, node.position.y);
      right = Math.max(right, node.position.x + card.offsetWidth);
      bottom = Math.max(bottom, node.position.y + card.offsetHeight);
    }
    const padding = 0.1;
    const width = (right - left) * (1 + padding * 2);
    const height = (bottom - top) * (1 + padding * 2);
    const zoom = Math.min(only ? 1 : MAX_ZOOM, Math.max(MIN_ZOOM, Math.min(box.width / width, box.height / height)));
    view = {
      zoom,
      x: box.width / 2 - ((left + right) / 2) * zoom,
      y: box.height / 2 - ((top + bottom) / 2) * zoom,
    };
    applyView();
    drawEdges();
  }

  // ── Cards ──────────────────────────────────────────────────────────────
  function replayOf(nodeId) {
    if (!replay.steps) return null;
    let found = null;
    replay.steps.slice(0, replay.index + 1).forEach((step, order) => {
      if (step.nodeId === nodeId) found = { order, status: step.status };
    });
    return found;
  }

  function erroredNodes() {
    return new Set(issues.filter((issue) => issue.severity === 'error').map((issue) => issue.nodeId));
  }

  function setConfig(nodeId, key, value, quiet = false) {
    nodes = nodes.map((node) => (node.id === nodeId ? { ...node, config: { ...node.config, [key]: value } } : node));
    revalidate({ quiet });
  }

  let isWiringAsked = false;
  /** The menus of channels change the height of the cards: the wires follow, once. */
  function drawEdgesSoon() {
    if (isWiringAsked) return;
    isWiringAsked = true;
    requestAnimationFrame(() => {
      isWiringAsked = false;
      if (host.isConnected) drawEdges();
    });
  }

  /** `ChannelSelect.svelte`. The card offers no empty choice, the side panel does. */
  function channelSelect({ id, value, compact, onPick }) {
    const select = el('select', {
      id,
      class: compact ? 'input input--sm wf-node__input' : 'input input--sm',
      'data-channel-list': true,
      'aria-label': compact ? text.wfn_pick_channel : text.lg_select_channel_ph,
    },
    el('option', { value: '', disabled: compact }, compact ? text.wfn_pick_channel : '-'),
    editing.channels.map((choice) => el('option', { value: choice.id }, `#${bare(choice.name)}`)));
    const picked = String(value ?? '');
    // Gone from Discord: said so rather than shown as nothing picked.
    if (/^\d{17,20}$/.test(picked) && !editing.channels.some((choice) => choice.id === picked)) {
      select.append(el('option', { value: picked }, picked));
    }
    select.value = picked;
    select.addEventListener('change', () => onPick(select.value));
    asChannels(select).then(drawEdgesSoon);
    return select;
  }

  /** A config field, on the card (`compact`) or in the side panel. */
  function configField(node, field, idPrefix, compact) {
    const value = node.config?.[field.key];
    const id = `${idPrefix}-${node.id}-${field.key}`;
    const set = (next, quiet) => setConfig(node.id, field.key, next, quiet);
    const small = compact ? 'input input--sm wf-node__input' : 'input input--sm';
    const onSelect = (select) => {
      select.addEventListener('change', () => set(select.value));
      return select;
    };
    if (field.type === 'channel') return channelSelect({ id, value, compact, onPick: (next) => set(next) });
    if (field.type === 'role') {
      const select = el('select', { id, class: small },
        el('option', { value: '' }, compact ? text.wfn_pick_role : '-'),
        editing.roles.map((choice) => el('option', { value: choice.id }, `@${bare(choice.name)}`)));
      select.value = String(value ?? '');
      return onSelect(select);
    }
    if (field.type === 'channels') return channelFilterField({ compact, value, onChange: (ids) => set(ids) });
    if (field.type === 'roles') return roleFilterField({ compact, value, onChange: (ids) => set(ids) });
    if (field.type === 'select') {
      const select = el('select', { id, class: small }, (field.options ?? []).map((option) => el('option', { value: option.value }, option.label)));
      select.value = String(value ?? field.defaultValue ?? '');
      return onSelect(select);
    }
    if (field.type === 'number') {
      const input = el('input', { id, type: 'number', class: small, min: field.min, max: field.max, value: Number(value ?? field.defaultValue ?? 0) });
      input.addEventListener('input', () => set(Number(input.value), true));
      input.addEventListener('change', () => set(Number(input.value)));
      return input;
    }
    if (field.type === 'boolean') {
      const box = el('input', { id, type: 'checkbox', class: 'wf-check', checked: Boolean(value ?? (compact ? field.defaultValue : false) ?? false) });
      box.addEventListener('change', () => set(box.checked));
      return compact ? el('label', { class: 'wf-node__check' }, box, el('span', {}, field.label)) : box;
    }
    if (field.type === 'cases') {
      const cases = Array.isArray(value) ? value : [];
      return el('div', { class: 'wf-cases' },
        cases.map((entry, index) => {
          const input = el('input', { class: 'input input--sm', 'aria-label': fill(text.wf_case_value, { n: index + 1 }), value: entry });
          const write = (quiet) => {
            const next = [...cases];
            next[index] = input.value;
            set(next, quiet);
          };
          input.addEventListener('input', () => write(true));
          input.addEventListener('change', () => write(false));
          return el('div', { class: 'wf-cases__row' }, input,
            el('button', { type: 'button', class: 'wf-icon-button wf-icon-button--danger', onclick: () => set(cases.filter((_, at) => at !== index)) }, icon('x', 11)));
        }),
        el('button', { type: 'button', class: 'wf-more', onclick: () => set([...cases, text.anx_delta_new]) }, text.wf_switch_add_case));
    }
    // The card draws only the kinds it knows; the panel, any other one as text,
    // except the slots of a « composed text », which its text decides.
    if (field.type === 'slots' || (compact && field.type !== 'text' && field.type !== 'textarea')) return null;
    const area = field.type === 'textarea';
    const input = el(area ? 'textarea' : 'input', {
      id,
      class: `${small}${area ? ' wf-node__area' : ''}`,
      rows: area ? (compact ? 2 : 3) : undefined,
      type: area ? undefined : 'text',
      placeholder: field.placeholder || (compact ? text.wfn_text_ph : undefined),
    });
    input.value = String(value ?? '');
    input.addEventListener('input', () => set(input.value, true));
    // A « composed text » takes its slots from its text: they show once typed.
    input.addEventListener('change', () => set(input.value));
    return input;
  }

  function handle(node, port, kind, exec) {
    const label = port.label || port.id;
    const title = exec
      ? (kind === 'target' ? text.wfn_exec_in : fill(text.wfn_exec_flow, { name: label }))
      : `${label} (Type: ${port.type})`;
    const dot = el('span', {
      class: `wf-handle wf-handle--${kind}${exec ? ' wf-handle--exec' : ''}`,
      title,
      'data-node': node.id,
      'data-handle': port.id,
      'data-kind': kind,
    });
    dot.style.setProperty('--port', PORT_COLORS[port.type] ?? '#94a3b8');
    return dot;
  }

  /** `WorkflowNodeCard.svelte`. */
  function nodeCard(node, errored) {
    const def = getNodeDef(node.type);
    const current = toGraph();
    const shaped = { id: node.id, type: node.type, position: { x: 0, y: 0 }, config: node.config };
    const outputs = def ? resolveNodeOutputs(shaped, current) : [];
    const inputs = def ? resolveNodeInputs(shaped) : [];
    const execInputs = inputs.filter((port) => port.type === 'Exec');
    const dataInputs = inputs.filter((port) => port.type !== 'Exec');
    const execOutputs = outputs.filter((port) => port.type === 'Exec');
    const dataOutputs = outputs.filter((port) => port.type !== 'Exec');
    const played = replayOf(node.id);
    const selected = node.id === selectedId;
    // One ring at a time: the failure, then the replay, then the selection.
    const ring = played?.status === 'ERROR' ? ' is-failed' : played ? ' is-played' : selected ? ' is-selected' : '';
    const card = el('div', {
      class: `wf-node${errored.has(node.id) && !selected ? ' has-error' : ''}${ring}`,
      'data-node': node.id,
    });
    card.style.setProperty('--accent', CATEGORY_ACCENT[def?.category ?? 'action'] ?? '#64748b');
    card.style.transform = `translate(${node.position.x}px, ${node.position.y}px)`;

    card.append(el('div', { class: 'wf-node__head' },
      el('span', { class: 'wf-node__dot' }),
      el('span', { class: 'wf-node__title' }, def?.label ?? node.type),
      played && el('span', { class: `wf-node__order wf-node__order--${String(played.status).toLowerCase()}` }, played.order + 1)));

    const body = el('div', { class: 'wf-node__body' });
    const execRows = Math.max(execInputs.length, execOutputs.length);
    if (execRows > 0) {
      body.append(el('div', { class: 'wf-node__ports wf-node__ports--exec' }, Array.from({ length: execRows }, (_, index) => {
        const inPort = execInputs[index];
        const outPort = execOutputs[index];
        const outLabel = outPort && (outPort.label || (def?.category === 'trigger' ? text.wfn_trigger : text.wfn_next));
        return el('div', { class: 'wf-node__port-row' },
          el('div', { class: 'wf-node__port wf-node__port--in' }, inPort && [handle(node, inPort, 'target', true), el('span', { class: 'wf-node__exec' }, icon('chevron-right', 10), inPort.label || text.wfn_in)]),
          el('div', { class: 'wf-node__port wf-node__port--out' }, outPort && [el('span', { class: 'wf-node__exec' }, outLabel, icon('chevron-right', 10)), handle(node, outPort, 'source', true)]));
      })));
    }
    if (def?.config?.length > 0) {
      body.append(el('div', { class: 'wf-node__config nodrag' }, def.config.map((field) => el('div', { class: 'wf-node__field' },
        field.type !== 'boolean' && el('label', { class: 'wf-node__label', for: `node-cfg-${node.id}-${field.key}` }, field.label),
        configField(node, field, 'node-cfg', true)))));
    }
    // Typed in place, for the data inputs no wire feeds.
    const unfed = dataInputs.filter((port) => !edges.some((edge) => edge.target === node.id && edge.targetHandle === port.id));
    if (unfed.length > 0) {
      body.append(el('div', { class: 'wf-node__direct' }, unfed.map((port) => {
        const id = `direct-input-${node.id}-${port.id}`;
        const name = port.label || port.id;
        let control = null;
        if (port.type === 'Channel' || port.type === 'Role') {
          const isChannel = port.type === 'Channel';
          const key = isChannel ? 'channelId' : 'roleId';
          const value = String(node.config?.[key] ?? node.config?.[port.id] ?? '');
          const pick = (next) => {
            nodes = nodes.map((each) => (each.id === node.id ? { ...each, config: { ...each.config, [port.id]: next, [key]: next } } : each));
            revalidate();
          };
          if (isChannel) control = channelSelect({ id, value, compact: true, onPick: pick });
          else {
            control = el('select', { id, class: 'input input--sm wf-node__input' },
              el('option', { value: '' }, text.wfn_pick_role),
              editing.roles.map((choice) => el('option', { value: choice.id }, `@${bare(choice.name)}`)));
            control.value = value;
            control.addEventListener('change', () => pick(control.value));
          }
        } else if (port.type === 'String' || port.type === 'Number') {
          const number = port.type === 'Number';
          const rich = !number && (port.id === 'text' || port.id === 'description');
          const input = el('input', {
            id,
            type: number ? 'number' : 'text',
            class: 'input input--sm wf-node__input',
            placeholder: number ? undefined : rich ? text.wfn_write_ph : text.wfn_value_ph,
          });
          input.value = number ? String(Number(node.config?.[port.id] ?? 0)) : String(node.config?.[port.id] ?? '');
          const read = () => (number ? Number(input.value) : input.value);
          input.addEventListener('input', () => setConfig(node.id, port.id, read(), true));
          control = rich
            ? el('div', { class: 'wf-node__rich' }, input, el('button', {
              type: 'button',
              class: 'wf-node__editor',
              onclick: () => messageEditor(node.id, port.id, fill(text.wfn_edit_field, { field: name })),
            }, icon('message-circle', 11), el('span', {}, text.wfn_editor)))
            : input;
        }
        return control && el('div', { class: 'wf-node__direct-field nodrag' },
          el('label', { class: 'wf-node__label', for: id }, fill(text.wfn_direct, { name })), control);
      })));
    }
    if (node.type === 'ConstText') {
      body.append(el('button', { type: 'button', class: 'wf-node__editor nodrag', onclick: () => messageEditor(node.id, 'value', text.wfn_edit_const) },
        icon('message-circle', 11), el('span', {}, text.wfn_editor)));
    }
    const dataRows = Math.max(dataInputs.length, dataOutputs.length);
    if (dataRows > 0) {
      body.append(el('div', { class: 'wf-node__ports' }, Array.from({ length: dataRows }, (_, index) => {
        const inPort = dataInputs[index];
        const outPort = dataOutputs[index];
        return el('div', { class: 'wf-node__port-row' },
          el('div', { class: 'wf-node__port wf-node__port--in' }, inPort && [handle(node, inPort, 'target', false), el('span', { class: 'wf-node__data', title: `Type: ${inPort.type}` }, inPort.label || inPort.id)]),
          el('div', { class: 'wf-node__port wf-node__port--out' }, outPort && [el('span', { class: 'wf-node__data', title: `Type: ${outPort.type}` }, outPort.label || outPort.id), handle(node, outPort, 'source', false)]));
      })));
    }
    card.append(body);
    if (readonly) for (const control of card.querySelectorAll('input, select, textarea, button')) control.disabled = true;
    return card;
  }

  function drawCards() {
    const errored = erroredNodes();
    cards.replaceChildren(...nodes.map((node) => nodeCard(node, errored)));
  }

  /** The error borders only, while one types. */
  function decorateErrors() {
    const errored = erroredNodes();
    for (const card of cards.children) card.classList.toggle('has-error', errored.has(card.dataset.node) && card.dataset.node !== selectedId);
  }

  // ── Wires ──────────────────────────────────────────────────────────────
  function portPoint(nodeId, handleId, kind) {
    const dot = cards.querySelector(`.wf-handle[data-node="${CSS.escape(nodeId)}"][data-handle="${CSS.escape(handleId)}"][data-kind="${kind}"]`);
    if (!dot) return null;
    const box = dot.getBoundingClientRect();
    return toFlow(box.left + box.width / 2, box.top + box.height / 2);
  }

  function isExecEdge(current, edge) {
    const source = current.nodes.find((node) => node.id === edge.source);
    if (!source) return false;
    return resolveNodeOutputs(source, current).find((port) => port.id === edge.sourceHandle)?.type === 'Exec';
  }

  function svg(tag, attributes) {
    const node = document.createElementNS('http://www.w3.org/2000/svg', tag);
    for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
    return node;
  }

  function drawEdges() {
    const current = toGraph();
    const animate = current.nodes.length <= ANIMATED_EDGE_NODE_LIMIT;
    wires.replaceChildren();
    for (const edge of edges) {
      const from = portPoint(edge.source, edge.sourceHandle ?? '', 'source');
      const to = portPoint(edge.target, edge.targetHandle ?? '', 'target');
      if (!from || !to) continue;
      const path = wirePath(from, to);
      const group = svg('g', { class: `wf-wire${edge.id === selectedEdgeId ? ' is-selected' : ''}${animate && isExecEdge(current, edge) ? ' is-animated' : ''}`, 'data-edge': edge.id });
      group.append(svg('path', { d: path, class: 'wf-wire__hit' }), svg('path', { d: path, class: 'wf-wire__path' }));
      wires.append(group);
    }
  }

  // ── Side panel ─────────────────────────────────────────────────────────
  function drawPanel() {
    if (readonly) return;
    const parts = [];
    const edge = edges.find((each) => each.id === selectedEdgeId);
    const node = nodes.find((each) => each.id === selectedId);
    const def = node ? getNodeDef(node.type) : undefined;
    if (edge) {
      const labelOf = (id) => getNodeDef(nodes.find((each) => each.id === id)?.type ?? '')?.label ?? id;
      parts.push(el('div', { class: 'wf-graph__box' },
        el('div', { class: 'wf-graph__box-head' },
          el('h3', { class: 'wf-label' }, text.wf_edge_selected),
          el('button', { type: 'button', class: 'wf-danger-button', title: text.wf_edge_delete_title, onclick: deleteSelectedEdge }, icon('trash', 12), el('span', {}, text.wf_edge_delete))),
        el('p', { class: 'wf-small wf-quiet' }, fill(text.wf_edge_links, { source: labelOf(edge.source), target: labelOf(edge.target) })),
        el('p', { class: 'wf-small wf-quiet' }, text.wf_edge_delete_hint)));
    } else if (node && def) {
      parts.push(el('div', { class: 'wf-graph__config' },
        el('div', { class: 'wf-graph__box-head' },
          el('h3', { class: 'wf-label' }, text.wf_node_config),
          el('button', { type: 'button', class: 'wf-icon-button wf-icon-button--danger', title: text.wf_delete_node, 'aria-label': text.wf_delete_node, onclick: deleteSelected }, icon('trash', 13))),
        el('p', { class: 'wf-strong wf-small' }, def.label),
        el('p', { class: 'wf-small wf-quiet' }, def.description),
        (def.config ?? []).map((field) => el('div', { class: 'wf-field' },
          el('label', { class: 'wf-label', for: `cfg-${node.id}-${field.key}` }, field.label),
          configField(node, field, 'cfg', false)))));
    } else {
      parts.push(el('div', { class: 'wf-graph__box' },
        el('h3', { class: 'wf-label wf-graph__tips' }, icon('info', 13), el('span', {}, text.wf_tips_title)),
        el('ul', { class: 'wf-graph__tip-list' },
          el('li', {}, el('strong', {}, text.wf_tip_direct_label), ' ', text.wf_tip_direct),
          el('li', {}, el('strong', {}, text.wf_tip_wysiwyg_label), ' ', text.wf_tip_wysiwyg),
          el('li', {}, el('strong', {}, text.wf_tip_dnd_label), ' ', text.wf_tip_dnd))));
    }
    parts.push(el('div', { class: 'wf-graph__issues' },
      el('h3', { class: 'wf-label' }, text.wf_issues),
      issues.length === 0
        ? el('p', { class: 'wf-small wf-ok' }, icon('check', 12), ' ', text.wf_no_issues)
        : el('ul', {}, issues.map((issue) => el('li', { class: `wf-issue wf-issue--${issue.severity}` }, issueText(issue))))));
    // The field one types in stays: only its siblings are drawn again.
    const typing = panel.contains(document.activeElement) ? document.activeElement : null;
    if (typing && (typing.matches('input[type="text"], input[type="number"], textarea, input:not([type])'))) {
      panel.querySelector('.wf-graph__issues')?.replaceWith(parts[parts.length - 1]);
      return;
    }
    panel.replaceChildren(...parts);
  }

  // ── Toolbar and palette ────────────────────────────────────────────────
  const undoButton = el('button', { type: 'button', class: 'wf-tool', title: fill(text.wf_undo_title, { mod: MOD_KEY }), onclick: undo }, icon('arrow-left', 14), el('span', {}, text.wf_undo));
  const staticNotice = el('span', { class: 'wf-tool wf-tool--note', title: fill(text.wf_edges_static_hint, { n: ANIMATED_EDGE_NODE_LIMIT }) }, icon('info', 12), el('span', {}, text.wf_edges_static));
  const filters = el('div', { class: 'wf-graph__filters' });
  const searchInput = el('input', { type: 'text', class: 'input input--sm', placeholder: text.wf_search_block, 'aria-label': text.wf_search_block });
  searchInput.addEventListener('input', () => {
    search = searchInput.value;
    drawPalette();
  });

  function drawToolbar() {
    if (readonly) return;
    undoButton.disabled = history.length < 2;
    staticNotice.hidden = nodes.length <= ANIMATED_EDGE_NODE_LIMIT;
    const labels = CATEGORY_LABELS();
    filters.replaceChildren(
      el('button', { type: 'button', class: `wf-tab${category === 'all' ? ' is-on' : ''}`, onclick: () => { category = 'all'; drawToolbar(); drawPalette(); } }, text.wf_filter_all_blocks),
      ...CATEGORIES.map((each) => el('button', { type: 'button', class: `wf-tab${category === each ? ' is-on' : ''}`, onclick: () => { category = each; drawToolbar(); drawPalette(); } },
        icon(CATEGORY_ICONS[each], 11), el('span', {}, labels[each]))),
    );
  }

  if (!readonly) {
    toolbar.append(
      el('div', { class: 'wf-graph__tools' },
        el('button', { type: 'button', class: 'wf-tool wf-tool--templates', onclick: templatePicker }, icon('sparkles', 14), el('span', {}, text.wf_templates_button)),
        undoButton,
        el('button', { type: 'button', class: 'wf-tool', title: text.wf_rearrange_title, onclick: rearrange }, icon('grid', 14), el('span', {}, text.wf_rearrange)),
        staticNotice,
        filters),
      el('label', { class: 'wf-search wf-graph__search' }, icon('search', 13), searchInput),
    );
  }

  function drawPalette() {
    if (readonly) return;
    const needle = search.trim().toLowerCase();
    const shown = OFFERED_NODE_CATALOG.filter((def) => (category === 'all' || def.category === category)
      && (!needle || def.label.toLowerCase().includes(needle) || def.description.toLowerCase().includes(needle) || def.type.toLowerCase().includes(needle)));
    palette.replaceChildren(
      el('div', {}, el('h3', { class: 'wf-label' }, text.wf_palette), el('p', { class: 'wf-small wf-quiet' }, text.wf_palette_hint)),
      shown.length === 0
        ? el('p', { class: 'wf-quiet wf-graph__none' }, text.wf_no_block_found)
        : el('div', { class: 'wf-graph__blocks' }, shown.map((def) => {
          // The wrapper carries the drag only: the button adds on click.
          const wrapper = el('div', { draggable: 'true', role: 'presentation' },
            el('button', { type: 'button', class: 'wf-block', title: def.description, onclick: () => addNodeAt(def.type) },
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

  // ── Changes ────────────────────────────────────────────────────────────
  function undo() {
    if (readonly || history.length < 2) return;
    history = history.slice(0, -1);
    const target = history[history.length - 1];
    nodes = target.nodes.map((node) => ({ ...node, position: { ...node.position }, config: { ...node.config } }));
    edges = target.edges.map((edge) => ({ ...edge }));
    selectedId = null;
    selectedEdgeId = null;
    revalidate({ keepHistory: true });
  }

  async function addNodeAt(type, position) {
    const def = getNodeDef(type);
    if (!def) return null;
    if (def.category === 'trigger') {
      // A graph has one trigger: the new one takes the old one's place, wires
      // included, once said.
      const previous = nodes.filter((node) => getNodeDef(node.type)?.category === 'trigger');
      if (previous.length > 0) {
        if (!await asks(text.wf_replace_trigger_confirm, { tone: 'warning' })) return null;
        const removed = new Set(previous.map((node) => node.id));
        nodes = nodes.filter((node) => !removed.has(node.id));
        edges = edges.filter((edge) => !removed.has(edge.source) && !removed.has(edge.target));
      }
    }
    const config = {};
    for (const field of def.config ?? []) if (field.defaultValue !== undefined) config[field.key] = field.defaultValue;
    const id = `${type}-${Date.now()}-${nextId++}`;
    nodes = [...nodes, { id, type, position: position ?? placeNewNode(toGraph()), config }];
    revalidate();
    return id;
  }

  function deleteSelected() {
    if (!selectedId) return;
    nodes = nodes.filter((node) => node.id !== selectedId);
    edges = edges.filter((edge) => edge.source !== selectedId && edge.target !== selectedId);
    selectedId = null;
    revalidate();
  }

  function deleteSelectedEdge() {
    if (!selectedEdgeId) return;
    edges = edges.filter((edge) => edge.id !== selectedEdgeId);
    selectedEdgeId = null;
    revalidate();
  }

  function rearrange() {
    const arranged = layoutGraph(toGraph());
    const byId = new Map(arranged.nodes.map((node) => [node.id, node.position]));
    nodes = nodes.map((node) => ({ ...node, position: { ...(byId.get(node.id) ?? node.position) } }));
    revalidate();
    fitView();
  }

  function isValidConnection(link) {
    const current = toGraph();
    const source = current.nodes.find((node) => node.id === link.source);
    const target = current.nodes.find((node) => node.id === link.target);
    if (!source || !target || source.id === target.id) return false;
    // The ports a « composed text » takes from its config included.
    const from = resolveNodeOutputs(source, current).find((port) => port.id === link.sourceHandle);
    const to = resolveNodeInputs(target).find((port) => port.id === link.targetHandle);
    return Boolean(from && to && canConnect(from.type, to.type));
  }

  function connect(link) {
    const id = edgeId(link);
    if (edges.some((edge) => edge.id === id)) return;
    edges = [...edges, { id, ...link }];
    revalidate();
  }

  // ── Pointer ────────────────────────────────────────────────────────────
  let gesture = null;

  canvas.addEventListener('pointerdown', (event) => {
    if (event.button !== 0 || event.target.closest('.wf-canvas__controls')) return;
    const dot = event.target.closest('.wf-handle');
    const card = event.target.closest('.wf-node');
    const wire = event.target.closest('.wf-wire');
    if (dot && !readonly) {
      event.preventDefault();
      const from = { nodeId: dot.dataset.node, handleId: dot.dataset.handle, kind: dot.dataset.kind };
      const start = portPoint(from.nodeId, from.handleId, from.kind);
      const line = svg('path', { class: 'wf-wire__draft' });
      wires.append(line);
      gesture = { type: 'wire', from, start, line };
    } else if (card && !event.target.closest('.nodrag, input, select, textarea, button, label')) {
      const node = nodes.find((each) => each.id === card.dataset.node);
      gesture = { type: 'card', node, card, x: event.clientX, y: event.clientY, origin: { ...node.position }, moved: false };
    } else if (wire) {
      selectEdge(wire.dataset.edge);
      return;
    } else if (!card) {
      gesture = { type: 'pan', x: event.clientX, y: event.clientY, origin: { x: view.x, y: view.y }, moved: false };
    } else {
      return;
    }
    canvas.setPointerCapture(event.pointerId);
  });

  canvas.addEventListener('pointermove', (event) => {
    if (!gesture) return;
    if (gesture.type === 'pan') {
      const dx = event.clientX - gesture.x;
      const dy = event.clientY - gesture.y;
      if (Math.abs(dx) + Math.abs(dy) > 3) gesture.moved = true;
      view = { ...view, x: gesture.origin.x + dx, y: gesture.origin.y + dy };
      applyView();
    } else if (gesture.type === 'card') {
      const dx = (event.clientX - gesture.x) / view.zoom;
      const dy = (event.clientY - gesture.y) / view.zoom;
      if (Math.abs(dx) + Math.abs(dy) > 3) gesture.moved = true;
      if (!gesture.moved || readonly) return;
      gesture.node.position = { x: gesture.origin.x + dx, y: gesture.origin.y + dy };
      gesture.card.style.transform = `translate(${gesture.node.position.x}px, ${gesture.node.position.y}px)`;
      drawEdges();
    } else if (gesture.type === 'wire' && gesture.start) {
      const point = toFlow(event.clientX, event.clientY);
      const outward = gesture.from.kind === 'source';
      gesture.line.setAttribute('d', outward ? wirePath(gesture.start, point) : wirePath(point, gesture.start));
    }
  });

  canvas.addEventListener('pointerup', (event) => {
    const done = gesture;
    gesture = null;
    if (!done) return;
    if (done.type === 'pan' && !done.moved) {
      selectedId = null;
      selectedEdgeId = null;
      onSelectNode?.(null);
      draw();
    } else if (done.type === 'card') {
      if (done.moved && !readonly) {
        revalidate();
      } else {
        selectedId = done.node.id;
        selectedEdgeId = null;
        onSelectNode?.(done.node.id);
        draw();
      }
    } else if (done.type === 'wire') {
      done.line.remove();
      const over = document.elementFromPoint(event.clientX, event.clientY)?.closest('.wf-handle');
      const { from } = done;
      if (over && over.dataset.kind !== from.kind) {
        const link = from.kind === 'source'
          ? { source: from.nodeId, sourceHandle: from.handleId, target: over.dataset.node, targetHandle: over.dataset.handle }
          : { source: over.dataset.node, sourceHandle: over.dataset.handle, target: from.nodeId, targetHandle: from.handleId };
        if (isValidConnection(link)) connect(link);
      } else if (!over) {
        // A wire let go in the void offers the block that would take it.
        const current = toGraph();
        const node = current.nodes.find((each) => each.id === from.nodeId);
        const ports = node ? (from.kind === 'source' ? resolveNodeOutputs(node, current) : resolveNodeInputs(node)) : [];
        const port = ports.find((each) => each.id === from.handleId);
        if (port) connectPicker({ ...from, portType: port.type });
      }
    }
  });

  canvas.addEventListener('wheel', (event) => {
    // Over the menu of a card, the wheel scrolls its list.
    if (event.target.closest('.channel-select')) return;
    event.preventDefault();
    zoomBy(event.deltaY < 0 ? 1.1 : 1 / 1.1, event.clientX, event.clientY);
  }, { passive: false });

  canvas.addEventListener('dragover', (event) => {
    event.preventDefault();
    event.dataTransfer.dropEffect = 'copy';
  });

  canvas.addEventListener('drop', (event) => {
    event.preventDefault();
    const type = event.dataTransfer?.getData('application/kotbo-node-type');
    if (!type) return;
    // Where it is dropped, the canvas moved or zoomed included.
    const point = toFlow(event.clientX, event.clientY);
    addNodeAt(type, { x: point.x - 80, y: point.y - 40 });
  });

  function selectEdge(id) {
    selectedEdgeId = id;
    selectedId = null;
    onSelectNode?.(null);
    draw();
  }

  function onKey(event) {
    if (readonly || !host.isConnected) return;
    if (event.target.closest?.('input, textarea, select, [contenteditable="true"], dialog')) return;
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'z') {
      event.preventDefault();
      undo();
      return;
    }
    if (event.key === 'Delete' || event.key === 'Backspace') {
      if (selectedEdgeId) deleteSelectedEdge();
      else if (selectedId) deleteSelected();
    }
  }
  addEventListener('keydown', onKey);

  // ── Dialogs ────────────────────────────────────────────────────────────
  function dialog(className, ...children) {
    const box = el('dialog', { class: `wf-dialog ${className}` }, ...children);
    box.addEventListener('click', (event) => {
      if (event.target === box) box.close();
    });
    box.addEventListener('close', () => box.remove());
    document.body.append(box);
    box.showModal();
    return box;
  }

  function dialogHead(title, close, extra) {
    return el('div', { class: 'wf-dialog__head' },
      el('div', { class: 'wf-dialog__title' }, title,
        el('button', { type: 'button', class: 'wf-icon-button', 'aria-label': text.wf_close, onclick: close }, icon('x', 15))),
      extra);
  }

  /** `ConnectPicker.svelte`: what takes the wire, the exact type first. */
  function connectPicker(target) {
    const searchBox = el('input', { type: 'text', class: 'input input--sm', placeholder: text.wf_search_block, 'aria-label': text.wf_search_block });
    const list = el('div', { class: 'wf-connect' });
    const matching = (def) => {
      const ports = target.kind === 'source' ? def.inputs : def.outputs;
      const fits = (port) => (target.kind === 'source' ? canConnect(target.portType, port.type) : canConnect(port.type, target.portType));
      return ports.find((port) => port.type === target.portType && fits(port)) ?? ports.find(fits) ?? null;
    };
    const dot = (type) => {
      const mark = el('span', { class: 'wf-port-dot' });
      mark.style.setProperty('--port', PORT_COLORS[type] ?? '#94a3b8');
      return mark;
    };
    let box = null;
    const drawList = () => {
      const needle = searchBox.value.trim().toLowerCase();
      const candidates = OFFERED_NODE_CATALOG
        // Nothing goes upstream of a trigger.
        .filter((def) => target.kind === 'target' || def.category !== 'trigger')
        .map((def) => ({ def, port: matching(def) }))
        .filter((entry) => entry.port !== null)
        .filter((entry) => !needle || entry.def.label.toLowerCase().includes(needle) || entry.def.description.toLowerCase().includes(needle));
      const exact = candidates.filter((entry) => entry.port.type === target.portType);
      const coerced = candidates.filter((entry) => entry.port.type !== target.portType);
      const item = (entry) => el('button', {
        type: 'button',
        class: 'wf-connect__item',
        onclick: async () => {
          box.close();
          const created = await addNodeAt(entry.def.type, placeNewNode(toGraph(), target.nodeId));
          if (!created) return;
          connect(target.kind === 'source'
            ? { source: target.nodeId, sourceHandle: target.handleId, target: created, targetHandle: entry.port.id }
            : { source: created, sourceHandle: entry.port.id, target: target.nodeId, targetHandle: target.handleId });
        },
      },
      el('span', { class: 'wf-choice__text' }, el('span', { class: 'wf-strong wf-small' }, entry.def.label), el('span', { class: 'wf-small wf-quiet' }, entry.def.description)),
      el('span', { class: 'wf-connect__port' }, dot(entry.port.type), entry.port.label || entry.port.type));
      list.replaceChildren(...(candidates.length === 0
        ? [el('p', { class: 'wf-quiet wf-graph__none' }, text.wf_no_block_found)]
        : [...exact.map(item), coerced.length > 0 && el('p', { class: 'wf-label wf-connect__group' }, text.wf_connect_coerced), ...coerced.map(item)].filter(Boolean)));
    };
    searchBox.addEventListener('input', drawList);
    drawList();
    box = dialog('wf-dialog--narrow',
      dialogHead(el('h3', { class: 'wf-strong wf-dialog__heading' }, dot(target.portType), fill(text.wf_connect_picker_title, { type: target.portType })), () => box.close(), searchBox),
      list);
    searchBox.focus();
  }

  /** The ready-made graphs; one replaces the whole graph, once said. */
  function templatePicker() {
    let box = null;
    box = dialog('wf-dialog--wide',
      dialogHead(el('div', { class: 'wf-dialog__heading' },
        el('span', { class: 'wf-choice__icon wf-choice__icon--amber' }, icon('sparkles', 18)),
        el('div', {}, el('h3', { class: 'wf-strong' }, text.wf_templates_modal_title), el('p', { class: 'wf-small wf-quiet' }, text.wf_templates_modal_desc))), () => box.close()),
      el('div', { class: 'wf-graph__templates' }, WORKFLOW_TEMPLATES.map((template) => el('button', {
        type: 'button',
        class: 'wf-graph__template',
        onclick: async () => {
          if (nodes.length > 0 && !await asks(text.wf_apply_template_confirm, { tone: 'warning' })) return;
          nodes = template.graph.nodes.map((node) => ({ id: node.id, type: node.type, position: { ...node.position }, config: { ...(node.config ?? {}) } }));
          edges = template.graph.edges.map((edge) => ({ ...edge }));
          box.close();
          revalidate();
          fitView();
          say(fill(text.wf_template_applied, { name: template.name }));
        },
      },
      el('span', { class: 'wf-graph__template-head' },
        el('span', { class: 'wf-choice__icon wf-choice__icon--amber' }, icon(template.icon, 16)),
        el('span', { class: 'wf-strong wf-small' }, template.name),
        el('span', { class: 'wf-pill' }, template.category)),
      el('span', { class: 'wf-small wf-quiet' }, template.description),
      el('span', { class: 'wf-graph__template-apply' }, `${text.wf_templates_apply} →`)))),
      el('div', { class: 'wf-dialog__foot' }, el('button', { type: 'button', class: 'btn btn-secondary btn-sm', onclick: () => box.close() }, text.wf_close)));
  }

  /**
   * `WorkflowMessageModal.svelte`: a fixed text of a node, with what Discord
   * will show. The engine replaces nothing in it.
   */
  function messageEditor(nodeId, key, title) {
    const node = nodes.find((each) => each.id === nodeId);
    const area = el('textarea', { id: 'msg-modal-input', class: 'input', rows: 5, placeholder: text.wfm_content_ph });
    area.value = String(node?.config?.[key] ?? '');
    const model = document.querySelector('template[data-message-preview]');
    const preview = model ? model.content.firstElementChild.cloneNode(true) : el('div');
    preview.querySelector('.discord-embed-preview')?.remove();
    const channel = preview.querySelector('.discord-message-preview__channel');
    if (channel) channel.textContent = `#${text.wfm_preview_channel}`;
    const content = preview.querySelector('.discord-message-preview__content');
    const show = () => {
      if (content) content.textContent = area.value.trim() ? area.value : text.wfm_preview_example;
    };
    area.addEventListener('input', show);
    show();
    let box = null;
    box = dialog('wf-dialog--wide',
      dialogHead(el('div', { class: 'wf-dialog__heading' },
        el('span', { class: 'wf-choice__icon' }, icon('message-circle', 18)),
        el('div', {}, el('h3', { class: 'wf-strong' }, title ?? text.wfm_edit_message), el('p', { class: 'wf-small wf-quiet' }, text.wfm_desc))), () => box.close()),
      el('div', { class: 'wf-dialog__body' },
        el('p', { class: 'wf-hint' }, icon('info', 13), el('span', {}, text.wfm_hint)),
        el('div', { class: 'wf-field' }, el('label', { class: 'wf-label', for: 'msg-modal-input' }, text.wfm_content), area),
        el('div', { class: 'wf-field' }, el('p', { class: 'wf-label wf-graph__tips' }, icon('camera', 12), el('span', {}, text.wfm_preview)), preview)),
      el('div', { class: 'wf-dialog__foot' },
        el('button', { type: 'button', class: 'btn btn-secondary btn-sm', onclick: () => box.close() }, text.common_cancel),
        el('button', { type: 'button', class: 'btn btn-primary btn-sm', onclick: () => { box.close(); setConfig(nodeId, key, area.value); } }, icon('check', 14), el('span', {}, text.wfm_apply))));
    area.focus();
  }

  // ── Drawing ────────────────────────────────────────────────────────────
  function draw() {
    drawCards();
    drawEdges();
    drawPanel();
    drawToolbar();
  }

  drawPalette();
  history = [snapshot()];
  draw();
  applyView();
  // Measured once laid out: the cards' sizes decide the framing.
  requestAnimationFrame(() => {
    fitView(selectedId);
    drawEdges();
  });

  return {
    destroy() {
      removeEventListener('keydown', onKey);
      host.replaceChildren();
    },
    /** The replay moved to another step. */
    showStep(index, focus = null) {
      replay = { ...replay, index };
      drawCards();
      drawEdges();
      if (focus) fitView(focus);
    },
  };
}
