// What changes the graph: blocks added, removed, arranged and linked.
import { getNodeDef, resolveNodeInputs, resolveNodeOutputs } from '../../../../../shared/workflow/catalog.js';
import { asks } from 'kotbo/notices';
import { canConnect } from '../../../../../shared/workflow/types.js';
import { layoutGraph, placeNewNode } from '../../../../../shared/workflow/layout.js';
import { text } from '../dom.js';

let nextId = 0;

function edgeId(link) {
  return `xy-edge__${link.source}${link.sourceHandle}-${link.target}${link.targetHandle}`;
}

export function addChanges(editor) {
  function undo() {
    if (editor.readonly || editor.history.length < 2) return;
    editor.history = editor.history.slice(0, -1);
    const target = editor.history[editor.history.length - 1];
    editor.nodes = target.nodes.map((node) => ({ ...node, position: { ...node.position }, config: { ...node.config } }));
    editor.edges = target.edges.map((edge) => ({ ...edge }));
    editor.selectedId = null;
    editor.selectedEdgeId = null;
    editor.revalidate({ keepHistory: true });
  }

  async function addNodeAt(type, position) {
    const def = getNodeDef(type);
    if (!def) return null;
    if (def.category === 'trigger') {
      // A graph has one trigger: the new one takes the old one's place, wires
      // included, once said.
      const previous = editor.nodes.filter((node) => getNodeDef(node.type)?.category === 'trigger');
      if (previous.length > 0) {
        if (!await asks(text.wf_replace_trigger_confirm, { tone: 'warning' })) return null;
        const removed = new Set(previous.map((node) => node.id));
        editor.nodes = editor.nodes.filter((node) => !removed.has(node.id));
        editor.edges = editor.edges.filter((edge) => !removed.has(edge.source) && !removed.has(edge.target));
      }
    }
    const config = {};
    for (const field of def.config ?? []) if (field.defaultValue !== undefined) config[field.key] = field.defaultValue;
    const id = `${type}-${Date.now()}-${nextId++}`;
    editor.nodes = [...editor.nodes, { id, type, position: position ?? placeNewNode(editor.toGraph()), config }];
    editor.revalidate();
    return id;
  }

  function deleteSelected() {
    if (!editor.selectedId) return;
    editor.nodes = editor.nodes.filter((node) => node.id !== editor.selectedId);
    editor.edges = editor.edges.filter((edge) => edge.source !== editor.selectedId && edge.target !== editor.selectedId);
    editor.selectedId = null;
    editor.revalidate();
  }

  function deleteSelectedEdge() {
    if (!editor.selectedEdgeId) return;
    editor.edges = editor.edges.filter((edge) => edge.id !== editor.selectedEdgeId);
    editor.selectedEdgeId = null;
    editor.revalidate();
  }

  function rearrange() {
    const arranged = layoutGraph(editor.toGraph());
    const byId = new Map(arranged.nodes.map((node) => [node.id, node.position]));
    editor.nodes = editor.nodes.map((node) => ({ ...node, position: { ...(byId.get(node.id) ?? node.position) } }));
    editor.revalidate();
    editor.fitView();
  }

  function isValidConnection(link) {
    const current = editor.toGraph();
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
    if (editor.edges.some((edge) => edge.id === id)) return;
    editor.edges = [...editor.edges, { id, ...link }];
    editor.revalidate();
  }

  Object.assign(editor, {
    undo, addNodeAt, deleteSelected, deleteSelectedEdge, rearrange, isValidConnection,
    connect,
  });
}
