// The settings of what is selected, and the issues of the graph.
import { getNodeDef } from '../../../../../shared/workflow/catalog.js';
import { el, fill, icon, text } from '../dom.js';
import { issueText } from '../issue_text.js';

export function addSidePanel(editor) {
  function drawPanel() {
    if (editor.readonly) return;
    const parts = [];
    const edge = editor.edges.find((each) => each.id === editor.selectedEdgeId);
    const node = editor.nodes.find((each) => each.id === editor.selectedId);
    const def = node ? getNodeDef(node.type) : undefined;
    if (edge) {
      const labelOf = (id) => getNodeDef(editor.nodes.find((each) => each.id === id)?.type ?? '')?.label ?? id;
      parts.push(el('div', { class: 'wf-graph__box' },
        el('div', { class: 'wf-graph__box-head' },
          el('h3', { class: 'wf-label' }, text.wf_edge_selected),
          el('button', { type: 'button', class: 'wf-danger-button', title: text.wf_edge_delete_title, onclick: editor.deleteSelectedEdge }, icon('trash', 12), el('span', {}, text.wf_edge_delete))),
        el('p', { class: 'wf-small wf-quiet' }, fill(text.wf_edge_links, { source: labelOf(edge.source), target: labelOf(edge.target) })),
        el('p', { class: 'wf-small wf-quiet' }, text.wf_edge_delete_hint)));
    } else if (node && def) {
      parts.push(el('div', { class: 'wf-graph__config' },
        el('div', { class: 'wf-graph__box-head' },
          el('h3', { class: 'wf-label' }, text.wf_node_config),
          el('button', { type: 'button', class: 'wf-icon-button wf-icon-button--danger', title: text.wf_delete_node, 'aria-label': text.wf_delete_node, onclick: editor.deleteSelected }, icon('trash', 13))),
        el('p', { class: 'wf-strong wf-small' }, def.label),
        el('p', { class: 'wf-small wf-quiet' }, def.description),
        (def.config ?? []).map((field) => el('div', { class: 'wf-field' },
          el('label', { class: 'wf-label', for: `cfg-${node.id}-${field.key}` }, field.label),
          editor.configField(node, field, 'cfg', false)))));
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
      editor.issues.length === 0
        ? el('p', { class: 'wf-small wf-ok' }, icon('check', 12), ' ', text.wf_no_issues)
        : el('ul', {}, editor.issues.map((issue) => el('li', { class: `wf-issue wf-issue--${issue.severity}` }, issueText(issue))))));
    // The field one types in stays: only its siblings are drawn again.
    const typing = editor.panel.contains(document.activeElement) ? document.activeElement : null;
    if (typing && (typing.matches('input[type="text"], input[type="number"], textarea, input:not([type])'))) {
      editor.panel.querySelector('.wf-graph__issues')?.replaceWith(parts[parts.length - 1]);
      return;
    }
    editor.panel.replaceChildren(...parts);
  }

  Object.assign(editor, { drawPanel });
}
