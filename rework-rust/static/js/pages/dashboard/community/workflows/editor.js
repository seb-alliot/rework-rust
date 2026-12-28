// The editing of an automation, as `Workflows.svelte` draws it: its name, on or
// off, the steps in sentences or the graph, the save and the trial. It opens
// from the address (`?edit=`, `?template=`) or on `kotbo:workflow-edit` (a
// shared code imported by `list.js`); the list is hidden meanwhile.
import { asks, notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { read } from 'kotbo/read';
import { send } from 'kotbo/send';
import { compileRecipe } from '../../../../shared/workflow/compile.js';
import { RECIPE_TEMPLATES } from '../../../../shared/workflow/recipeTemplates.js';
import { hasBlockingIssue } from '../../../../shared/workflow/validate.js';
import { el, fill, icon, templateNames, text } from './dom.js';
import { goTo } from './kept_filters.js';
import { recipeEditor } from './recipe_editor.js';

/**
 * What a save would change, positions left out: the canvas rewrites them by
 * itself, and the page would think it changed on opening. `workflowDraftKey`.
 */
function draftKey(form, graph) {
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

function reasonOf(error) {
  return error?.explained || error?.reason || text.wf_error;
}

onPage('[data-workflow-app]', (app, signal) => {
  const list = document.querySelector('[data-workflow-list]');
  if (!list || app.dataset.mayConfigure !== 'true') return;
  const { api, here, zone } = app.dataset;
  const guildName = app.dataset.guild ?? '';

  const state = {
    editingId: null,
    form: { name: '', description: '', enabled: false },
    graph: { nodes: [], edges: [] },
    issues: [],
    tab: 'steps',
    advancedOnly: false,
    saving: false,
    testing: false,
    saved: null,
    warnings: [],
    focusNodeId: null,
  };
  let editor = null;

  const isDirty = () => state.saved !== null && draftKey(state.form, state.graph) !== state.saved;
  const blocking = () => state.issues.filter((issue) => issue.severity === 'error');

  addEventListener('beforeunload', (event) => {
    if (isDirty()) event.preventDefault();
  }, { signal });
  signal.addEventListener('abort', () => editor?.destroy(), { once: true });

  // ── The page's frame ───────────────────────────────────────────────────
  const header = document.querySelector('.page-header');
  let actions = header?.querySelector('.page-header__actions');
  if (header && !actions) {
    actions = el('div', { class: 'page-header__actions' });
    header.append(actions);
  }

  const back = el('button', { type: 'button', class: 'btn btn-secondary btn-sm', onclick: leave }, text.wf_back);
  const testButton = el('button', { type: 'button', class: 'btn btn-secondary btn-sm', title: text.wf_test_hint, onclick: runTest });
  const saveButton = el('button', { type: 'button', class: 'btn btn-primary btn-sm', onclick: save });
  const status = el('span', { class: 'wf-status', role: 'status' });

  function drawButtons() {
    const blocked = hasBlockingIssue(state.issues);
    testButton.disabled = state.testing || state.graph.nodes.length === 0 || blocked;
    testButton.replaceChildren(icon(state.testing ? 'refresh-cw' : 'play', 14, state.testing ? 'wf-spin' : ''), state.testing ? text.wf_testing : text.wf_test);
    saveButton.disabled = state.saving || blocked;
    saveButton.replaceChildren(icon(state.saving ? 'refresh-cw' : 'check', 14, state.saving ? 'wf-spin' : ''), state.saving ? text.wf_saving : text.wf_save);
  }

  // ── The editing view ───────────────────────────────────────────────────
  const view = el('div', { class: 'wf-editor' });
  const replayView = el('div', { class: 'wf-replay-view', hidden: true });
  app.append(view, replayView);

  const name = el('input', { id: 'wf-name', class: 'input', placeholder: text.wf_name_example });
  name.addEventListener('input', () => {
    state.form.name = name.value;
  });
  const enabled = el('input', { type: 'checkbox', class: 'wf-check' });
  enabled.addEventListener('change', () => {
    state.form.enabled = enabled.checked;
  });
  const stepsTab = el('button', { type: 'button', class: 'wf-tab', onclick: () => showTab('steps') }, text.wf_tab_steps);
  const graphTab = el('button', { type: 'button', class: 'wf-tab', onclick: () => showTab('graph') }, text.wf_tab_graph);
  const advanced = el('p', { class: 'wf-banner wf-banner--warning', hidden: true }, icon('alert-triangle', 13), el('span', {}, text.wf_advanced_notice));
  const incomplete = el('p', { class: 'wf-banner wf-banner--warning', hidden: true });
  const warnings = el('div', { class: 'wf-warnings', hidden: true });
  const body = el('div', { class: 'wf-editor__body' });

  view.append(
    el('div', { class: 'wf-editor__head' },
      el('div', { class: 'wf-field wf-editor__name' }, el('label', { class: 'wf-label', for: 'wf-name' }, text.wf_name), name),
      el('label', { class: 'wf-enabled' }, enabled, el('span', {}, text.wf_enabled)),
      el('div', { class: 'wf-tabs', role: 'group' }, stepsTab, graphTab)),
    advanced,
    incomplete,
    warnings,
    body,
  );

  function drawChecks() {
    const count = blocking().length;
    incomplete.hidden = count === 0;
    incomplete.replaceChildren(icon('alert-triangle', 13), fill(text.wf_incomplete, { n: count }));
    drawButtons();
  }

  function drawWarnings() {
    warnings.hidden = state.warnings.length === 0;
    warnings.replaceChildren(
      el('p', { class: 'wf-warnings__title' }, icon('alert-triangle', 13), text.wf_save_warnings_title),
      el('ul', {}, state.warnings.map((warning) => el('li', {},
        el('span', {}, warning.message),
        el('button', { type: 'button', class: 'wf-link', onclick: () => showStep(warning.nodeId) }, text.wf_save_warnings_show)))),
      el('p', { class: 'wf-small wf-quiet' }, text.wf_save_warnings_hint),
    );
  }

  const changed = (graph, issues) => {
    state.graph = graph;
    state.issues = issues;
    drawChecks();
  };

  async function drawBody() {
    editor?.destroy();
    editor = null;
    stepsTab.classList.toggle('is-on', state.tab === 'steps');
    graphTab.classList.toggle('is-on', state.tab === 'graph');
    stepsTab.disabled = state.advancedOnly;
    advanced.hidden = !state.advancedOnly;
    if (state.tab === 'steps') {
      editor = recipeEditor(body, {
        graph: state.graph,
        focusNodeId: state.focusNodeId,
        api, here, zone, guildName,
        onChange: changed,
        onUnsupported: () => {
          state.advancedOnly = true;
          state.tab = 'graph';
          drawBody();
        },
      });
      return;
    }
    const { graphEditor } = await import('./graph_editor.js');
    if (state.tab !== 'graph' || signal.aborted) return;
    editor = graphEditor(body, { graph: state.graph, focusNodeId: state.focusNodeId, onChange: changed, say });
  }

  function showTab(tab) {
    if (tab === state.tab) return;
    state.tab = tab;
    drawBody();
  }

  /** Shows a step, even when it already was. */
  function showStep(nodeId) {
    state.focusNodeId = nodeId;
    drawBody();
  }

  function open({ id = null, form, graph, focusNodeId = null }) {
    state.editingId = id;
    state.form = { ...form };
    state.graph = graph;
    state.issues = [];
    state.advancedOnly = false;
    state.tab = 'steps';
    state.focusNodeId = focusNodeId;
    state.warnings = [];
    state.saved = draftKey(state.form, state.graph);
    name.value = state.form.name;
    enabled.checked = state.form.enabled;
    list.hidden = true;
    app.hidden = false;
    view.hidden = false;
    replayView.hidden = true;
    actions?.replaceChildren(back, testButton, saveButton, status);
    drawWarnings();
    drawChecks();
    drawBody();
    scrollTo({ top: 0 });
  }

  /** Back to the list, once said that the changes would be lost. */
  async function leave() {
    const question = `${text.banner_unsaved_title}\n${fill(text.banner_unsaved_desc, { page: text.wf_page_title })}`;
    if (isDirty() && !await asks(question, { confirmLabel: text.banner_unsaved_leave, tone: 'warning' })) return;
    state.saved = null;
    goTo();
  }

  function say(words) {
    status.textContent = words;
    clearTimeout(say.timer);
    say.timer = setTimeout(() => {
      status.textContent = '';
    }, 4000);
  }

  async function save() {
    if (state.saving) return;
    if (!state.form.name.trim()) {
      notices.error(text.wf_need_name);
      name.focus();
      return;
    }
    if (hasBlockingIssue(state.issues)) {
      notices.error(text.wf_steps_incomplete);
      return;
    }
    state.saving = true;
    drawButtons();
    try {
      const payload = {
        name: state.form.name,
        description: state.form.description || null,
        enabled: state.form.enabled,
        graph: state.graph,
      };
      const result = state.editingId
        ? await send('PUT', `${api}/workflows/${state.editingId}`, payload)
        : await send('POST', `${api}/workflows`, payload);
      if (result?.workflow) {
        state.editingId = result.workflow.id;
        // Reloading the page opens the automation saved, not a new draft.
        if (!signal.aborted) history.replaceState(history.state, '', `${here}?edit=${encodeURIComponent(state.editingId)}`);
      }
      state.saved = draftKey(state.form, state.graph);
      state.warnings = result?.warnings ?? [];
      drawWarnings();
      if (state.warnings.length > 0) notices.warning(fill(text.wf_saved_with_warnings, { n: state.warnings.length }));
      else say(text.wf_saved);
    } catch (error) {
      notices.error(reasonOf(error));
    } finally {
      state.saving = false;
      drawButtons();
    }
  }

  /** A dry run of the draft, its trace shown by the replay (`replay.js`). */
  async function runTest() {
    if (state.testing) return;
    if (hasBlockingIssue(state.issues)) {
      notices.error(text.wf_steps_incomplete);
      return;
    }
    state.testing = true;
    drawButtons();
    try {
      const { openTest } = await import('./replay.js');
      await openTest(replayView, {
        api,
        graph: state.graph,
        workflowId: state.editingId,
        actions,
        show: () => {
          view.hidden = true;
          replayView.hidden = false;
        },
        // Back from a trial: to the draft, on the step that failed if any.
        back: (failedNodeId) => {
          replayView.hidden = true;
          replayView.replaceChildren();
          view.hidden = false;
          actions?.replaceChildren(back, testButton, saveButton, status);
          state.focusNodeId = failedNodeId;
          drawBody();
        },
      });
    } catch (error) {
      notices.error(reasonOf(error));
    } finally {
      state.testing = false;
      drawButtons();
    }
  }

  // ── Opening ────────────────────────────────────────────────────────────
  async function edit(id, focusNodeId = null) {
    try {
      const result = await read(`${api}/workflows/${encodeURIComponent(id)}`);
      if (!result?.workflow || signal.aborted) return;
      open({
        id,
        form: { name: result.workflow.name, description: result.workflow.description ?? '', enabled: result.workflow.enabled },
        graph: result.workflow.graph,
        focusNodeId,
      });
    } catch (error) {
      notices.error(reasonOf(error));
    }
  }

  function startFrom(templateId) {
    if (templateId === 'blank') {
      open({ form: { name: '', description: '', enabled: false }, graph: { nodes: [], edges: [] } });
      return;
    }
    const template = RECIPE_TEMPLATES.find((entry) => entry.id === templateId);
    if (template) open({ form: { name: templateNames[template.id] ?? '', description: '', enabled: false }, graph: compileRecipe(template.build()) });
  }

  addEventListener('kotbo:workflow-edit', ({ detail }) => {
    open({ form: { name: detail.name, description: detail.description ?? '', enabled: false }, graph: detail.graph });
    if (detail.notice) say(detail.notice);
  }, { signal });

  /** For the replay's « fix in the editor ». */
  addEventListener('kotbo:workflow-fix', ({ detail }) => {
    edit(detail.workflowId, detail.nodeId ?? null);
  }, { signal });

  const address = new URL(location.href);
  const templateId = address.searchParams.get('template');
  const editId = address.searchParams.get('edit');
  if (templateId) {
    // Taken out at once: reloading the page must not open a draft again.
    address.searchParams.delete('template');
    history.replaceState(history.state, '', address);
    startFrom(templateId);
  } else if (editId) {
    edit(editId, address.searchParams.get('focus'));
  }
});
