// The editor in sentences: `RecipeEditor.svelte`, `StepCard.svelte`,
// `StepPicker.svelte` and `TriggerPicker.svelte`. It works on a recipe and only
// hands out a graph: the recipe is compiled again at each change, so the graph
// view, the checks and the save see exactly what the engine will run.
import { getTrigger } from '../../../../shared/workflow/library.js';
import { compileRecipe, stepIdOfNode } from '../../../../shared/workflow/compile.js';
import { decompileGraph } from '../../../../shared/workflow/decompile.js';
import { validateGraph } from '../../../../shared/workflow/validate.js';
import { el, text } from './dom.js';
import { issueText } from './issue_text.js';
import { addChanges } from './recipe_editor/changes.js';
import { addStepCards } from './recipe_editor/step_card.js';
import { addSections } from './recipe_editor/sections.js';
import { addPickers } from './recipe_editor/pickers.js';

/**
 * Draws the editor in `host`. `onChange(graph, issues)` follows each change,
 * `onUnsupported()` says the graph can't be read as sentences.
 */
export function recipeEditor(host, { graph, focusNodeId = null, api, here, zone, guildName, onChange, onUnsupported }) {
  // What the modules of `recipe_editor/` share: the recipe, and what each can do.
  const editor = {};

  editor.recipe = { trigger: { type: '' }, steps: [] };
  editor.changingTrigger = false;
  editor.rawSchedule = false;
  const previews = new Set();
  const focusStepId = focusNodeId ? stepIdOfNode(focusNodeId) : null;
  let scrolled = false;

  // ── Reading the graph ──────────────────────────────────────────────────
  if (graph.nodes.length === 0) {
    editor.changingTrigger = true;
  } else {
    const read = decompileGraph(graph);
    // A trigger unknown to the library would show the picker in place of the
    // steps, and any click on it would erase them.
    if (!read || !getTrigger(read.trigger.type)) {
      onUnsupported?.();
      return { destroy() {} };
    }
    editor.recipe = read;
    // A template comes with fields left empty on purpose: its checks go up at
    // once, or saving would look possible before the first change.
    onChange(graph, validateGraph(graph));
  }

  const issuesOf = () => (editor.recipe.trigger.type ? validateGraph(compileRecipe(editor.recipe)) : []);

  /** Each step's problems, the node id carrying the step's. */
  function problemsByStep() {
    const map = new Map();
    for (const issue of issuesOf()) {
      if (!issue.nodeId || issue.severity !== 'error') continue;
      const stepId = stepIdOfNode(issue.nodeId);
      map.set(stepId, [...(map.get(stepId) ?? []), issue.code === 'MISSING_INPUT' ? text.wf_field_missing : issueText(issue)]);
    }
    return map;
  }

  function publish() {
    const compiled = compileRecipe(editor.recipe);
    onChange(compiled, validateGraph(compiled));
  }

  /** `quiet` while one types: the problems are refreshed, the fields kept. */
  function update(next, quiet = false) {
    editor.recipe = next;
    publish();
    if (quiet) editor.refreshProblems();
    else render();
  }

  Object.assign(editor, {
    host, api, here, zone, guildName, previews, focusStepId, problemsByStep, update, render,
  });
  addChanges(editor);
  addStepCards(editor);
  addSections(editor);
  addPickers(editor);

  function render() {
    const trigger = getTrigger(editor.recipe.trigger.type);
    host.replaceChildren(el('div', { class: 'wf-recipe' },
      editor.triggerSection(),
      trigger && !editor.changingTrigger && editor.stepsSection()));
    if (!scrolled && focusStepId) {
      scrolled = true;
      host.querySelector(`[data-step="${CSS.escape(focusStepId)}"]`)?.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }
  }

  render();
  return {
    destroy() {
      host.replaceChildren();
    },
  };
}
