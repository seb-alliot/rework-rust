// The save of the editor's draft, by the form `#wf-save` that htmx sends: the server
// answers with the warnings, and `kotbo:workflow-saved` with the id
// (`save_workflow` in `workflows/writes.rs`).

/**
 * What a save would change, positions left out: the canvas rewrites them by
 * itself, and the page would think it changed on opening. `workflowDraftKey`.
 */
export function draftKey(form, graph) {
  return JSON.stringify({
    name: form.name,
    description: form.description,
    enabled: form.enabled,
    nodes: (graph.nodes ?? []).map((node) => ({
      id: node.id,
      type: node.type,
      config: node.config && Object.keys(node.config).length > 0 ? node.config : null,
    })),
    edges: (graph.edges ?? []).map((edge) => [edge.source, edge.sourceHandle, edge.target, edge.targetHandle]),
  });
}

/**
 * Fills the form with the draft of `state` as it leaves, unless `isReady()` says it
 * can't, and calls `done({id, warnings})` once it is saved.
 */
export function sendsDraft(app, signal, { state, isReady, drawButtons, done }) {
  const form = app.querySelector('#wf-save');
  // What was sent: an edit made meanwhile is still to save.
  let sent = null;

  // On the way down, before htmx hears of it.
  app.addEventListener('submit', (event) => {
    if (event.target !== form) return;
    if (state.saving || !isReady()) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    form.elements.automation.value = JSON.stringify({
      id: state.editingId,
      name: state.form.name,
      description: state.form.description || null,
      enabled: state.form.enabled,
      graph: state.graph,
    });
    sent = draftKey(state.form, state.graph);
    state.saving = true;
    drawButtons();
  }, { capture: true, signal });

  form.addEventListener('kotbo:workflow-saved', ({ detail }) => {
    state.saved = sent;
    done(detail);
  }, { signal });

  form.addEventListener('htmx:afterRequest', () => {
    state.saving = false;
    drawButtons();
  }, { signal });
}
