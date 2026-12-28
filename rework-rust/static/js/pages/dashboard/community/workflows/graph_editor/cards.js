// The cards of the graph: `WorkflowNodeCard.svelte`.
import { getNodeDef, resolveNodeInputs, resolveNodeOutputs } from '../../../../../shared/workflow/catalog.js';
import { PORT_COLORS } from '../../../../../shared/workflow/types.js';
import { bare, editing, el, fill, icon, text } from '../dom.js';
import { CATEGORY_ACCENT } from './block_choices.js';

export function addCards(editor) {
  function replayOf(nodeId) {
    if (!editor.replay.steps) return null;
    let found = null;
    editor.replay.steps.slice(0, editor.replay.index + 1).forEach((step, order) => {
      if (step.nodeId === nodeId) found = { order, status: step.status };
    });
    return found;
  }

  function erroredNodes() {
    return new Set(editor.issues.filter((issue) => issue.severity === 'error').map((issue) => issue.nodeId));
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
    const current = editor.toGraph();
    const shaped = { id: node.id, type: node.type, position: { x: 0, y: 0 }, config: node.config };
    const outputs = def ? resolveNodeOutputs(shaped, current) : [];
    const inputs = def ? resolveNodeInputs(shaped) : [];
    const execInputs = inputs.filter((port) => port.type === 'Exec');
    const dataInputs = inputs.filter((port) => port.type !== 'Exec');
    const execOutputs = outputs.filter((port) => port.type === 'Exec');
    const dataOutputs = outputs.filter((port) => port.type !== 'Exec');
    const played = replayOf(node.id);
    const selected = node.id === editor.selectedId;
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
        editor.configField(node, field, 'node-cfg', true)))));
    }
    // Typed in place, for the data inputs no wire feeds.
    const unfed = dataInputs.filter((port) => !editor.edges.some((edge) => edge.target === node.id && edge.targetHandle === port.id));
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
            editor.nodes = editor.nodes.map((each) => (each.id === node.id ? { ...each, config: { ...each.config, [port.id]: next, [key]: next } } : each));
            editor.revalidate();
          };
          if (isChannel) control = editor.channelSelect({ id, value, compact: true, onPick: pick });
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
          input.addEventListener('input', () => editor.setConfig(node.id, port.id, read(), true));
          control = rich
            ? el('div', { class: 'wf-node__rich' }, input, el('button', {
              type: 'button',
              class: 'wf-node__editor',
              onclick: () => editor.messageEditor(node.id, port.id, fill(text.wfn_edit_field, { field: name })),
            }, icon('message-circle', 11), el('span', {}, text.wfn_editor)))
            : input;
        }
        return control && el('div', { class: 'wf-node__direct-field nodrag' },
          el('label', { class: 'wf-node__label', for: id }, fill(text.wfn_direct, { name })), control);
      })));
    }
    if (node.type === 'ConstText') {
      body.append(el('button', { type: 'button', class: 'wf-node__editor nodrag', onclick: () => editor.messageEditor(node.id, 'value', text.wfn_edit_const) },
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
    if (editor.readonly) for (const control of card.querySelectorAll('input, select, textarea, button')) control.disabled = true;
    return card;
  }

  function drawCards() {
    const errored = erroredNodes();
    editor.cards.replaceChildren(...editor.nodes.map((node) => nodeCard(node, errored)));
  }

  /** The error borders only, while one types. */
  function decorateErrors() {
    const errored = erroredNodes();
    for (const card of editor.cards.children) card.classList.toggle('has-error', errored.has(card.dataset.node) && card.dataset.node !== editor.selectedId);
  }

  Object.assign(editor, { drawCards, decorateErrors });
}
