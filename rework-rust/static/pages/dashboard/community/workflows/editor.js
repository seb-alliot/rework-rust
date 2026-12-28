// The editing of an automation, as `Workflows.svelte` draws it: its name, on or
// off, the steps in sentences or the graph, the save and the trial. The server
// draws its frame (`workflows/editor.html`) and answers a save with what the bot
// won't be able to do. It opens from the address (`?edit=`, `?template=`) or on
// `kotbo:workflow-edit` (a shared code imported by `list.js`); the list is hidden
// meanwhile.
import { asks, notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { read } from 'kotbo/read';
import { compileRecipe } from './workflow_format/compile.js';
import { RECIPE_TEMPLATES } from './workflow_format/recipeTemplates.js';
import { hasBlockingIssue } from './workflow_format/validate.js';
import { fill, templateNames, text } from './dom.js';
import { draftKey, sendsDraft } from './draft_save.js';
import { goTo } from './kept_filters.js';
import { headerActions, reasonOf } from './page_frame.js';
import { recipeEditor } from './recipe_editor.js';

/** A button says what it is doing: both of its states are drawn by the server. */
function showBusy(button, isBusy) {
  button.querySelector('[data-idle]').hidden = isBusy;
  button.querySelector('[data-busy]').hidden = !isBusy;
}

onPage('[data-workflow-app]', (app, signal) => {
  const list = document.querySelector('[data-workflow-list]');
  const view = app.querySelector('[data-workflow-editor]');
  if (!list || !view) return;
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
  const actions = headerActions();
  const buttons = app.querySelector('[data-editor-buttons]').content.cloneNode(true);
  const testButton = buttons.querySelector('[data-editor-test]');
  const saveButton = buttons.querySelector('[data-editor-save]');
  const status = buttons.querySelector('[data-editor-status]');
  const ownActions = [...buttons.children];
  buttons.querySelector('[data-editor-leave]').addEventListener('click', leave);
  testButton.addEventListener('click', runTest);

  function drawButtons() {
    const blocked = hasBlockingIssue(state.issues);
    testButton.disabled = state.testing || state.graph.nodes.length === 0 || blocked;
    showBusy(testButton, state.testing);
    saveButton.disabled = state.saving || blocked;
    showBusy(saveButton, state.saving);
  }

  // ── The editing view ───────────────────────────────────────────────────
  const replayView = app.querySelector('[data-editor-replay]');
  const name = view.querySelector('#wf-name');
  const enabled = view.querySelector('[data-editor-enabled]');
  const tabs = [...view.querySelectorAll('[data-editor-tab]')];
  const advanced = view.querySelector('[data-editor-advanced]');
  const incomplete = view.querySelector('[data-editor-incomplete]');
  const body = view.querySelector('[data-editor-body]');

  name.addEventListener('input', () => {
    state.form.name = name.value;
  }, { signal });
  enabled.addEventListener('change', () => {
    state.form.enabled = enabled.checked;
  }, { signal });
  view.addEventListener('click', ({ target }) => {
    const tab = target.closest('[data-editor-tab]');
    if (tab) showTab(tab.dataset.editorTab);
    const shows = target.closest('[data-shows-step]');
    if (shows) showStep(shows.dataset.showsStep);
  }, { signal });

  function drawChecks() {
    const count = blocking().length;
    incomplete.hidden = count === 0;
    incomplete.querySelector('span').textContent = fill(text.wf_incomplete, { n: count });
    drawButtons();
  }

  /** Those of the automation edited before are not of this one. */
  function clearWarnings() {
    const warnings = view.querySelector('#wf-warnings');
    warnings.hidden = true;
    warnings.replaceChildren();
  }

  const changed = (graph, issues) => {
    state.graph = graph;
    state.issues = issues;
    drawChecks();
  };

  async function drawBody() {
    editor?.destroy();
    editor = null;
    for (const tab of tabs) {
      tab.classList.toggle('is-on', tab.dataset.editorTab === state.tab);
      tab.disabled = state.advancedOnly && tab.dataset.editorTab === 'steps';
    }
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
    state.saved = draftKey(state.form, state.graph);
    name.value = state.form.name;
    enabled.checked = state.form.enabled;
    list.hidden = true;
    app.hidden = false;
    view.hidden = false;
    replayView.hidden = true;
    actions?.replaceChildren(...ownActions);
    clearWarnings();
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

  sendsDraft(app, signal, {
    state,
    isReady,
    drawButtons,
    done({ id, warnings }) {
      state.editingId = id;
      // Reloading the page opens the automation saved, not a new draft.
      history.replaceState(history.state, '', `${here}?edit=${encodeURIComponent(id)}`);
      if (warnings === 0) say(text.wf_saved);
    },
  });

  function isReady() {
    if (!state.form.name.trim()) {
      notices.error(text.wf_need_name);
      name.focus();
      return false;
    }
    if (hasBlockingIssue(state.issues)) {
      notices.error(text.wf_steps_incomplete);
      return false;
    }
    return true;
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
          actions?.replaceChildren(...ownActions);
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
