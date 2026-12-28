// The dialogs: what takes a wire, the ready-made graphs and the text of a message.
import { asks } from 'kotbo/notices';
import { PORT_COLORS, canConnect } from '../../../../../shared/workflow/types.js';
import { placeNewNode } from '../../../../../shared/workflow/layout.js';
import { WORKFLOW_TEMPLATES } from '../graph_templates.js';
import { el, fill, icon, text } from '../dom.js';
import { OFFERED_NODE_CATALOG } from './block_choices.js';

export function addDialogs(editor) {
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
          const created = await editor.addNodeAt(entry.def.type, placeNewNode(editor.toGraph(), target.nodeId));
          if (!created) return;
          editor.connect(target.kind === 'source'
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
          if (editor.nodes.length > 0 && !await asks(text.wf_apply_template_confirm, { tone: 'warning' })) return;
          editor.nodes = template.graph.nodes.map((node) => ({ id: node.id, type: node.type, position: { ...node.position }, config: { ...(node.config ?? {}) } }));
          editor.edges = template.graph.edges.map((edge) => ({ ...edge }));
          box.close();
          editor.revalidate();
          editor.fitView();
          editor.say(fill(text.wf_template_applied, { name: template.name }));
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
    const node = editor.nodes.find((each) => each.id === nodeId);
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
        el('button', { type: 'button', class: 'btn btn-primary btn-sm', onclick: () => { box.close(); editor.setConfig(nodeId, key, area.value); } }, icon('check', 14), el('span', {}, text.wfm_apply))));
    area.focus();
  }

  Object.assign(editor, { connectPicker, templatePicker, messageEditor });
}
