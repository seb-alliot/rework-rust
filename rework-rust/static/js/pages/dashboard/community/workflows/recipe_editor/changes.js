// What changes the recipe: its trigger, its steps and their tests.
import {
  availableConditions,
  contextTokens,
  getAction,
  tokensOfType,
} from '../../../../../shared/workflow/library.js';
import {
  TRIGGER_THRESHOLD_KEY,
  getNodeDef,
  isMemberDaysTrigger,
} from '../../../../../shared/workflow/catalog.js';
import { DEFAULT_SCHEDULE, scheduleToCron } from '../../../../../shared/workflow/cron.js';
import { newStepId } from '../../../../../shared/workflow/recipe.js';

export function addChanges(editor) {
  /** The milestone of a trigger, if it has one. */
  const thresholdOf = (type) => getNodeDef(type)?.config?.find((field) => field.key === TRIGGER_THRESHOLD_KEY);

  function pickTrigger(type) {
    // Another trigger gives another context: the steps would point at nothing,
    // so they go, unless there are none or the trigger stays.
    const keep = editor.recipe.trigger.type === type || editor.recipe.steps.length === 0;
    const config = type === 'OnSchedule'
      ? { cron: editor.recipe.trigger.config?.cron ?? scheduleToCron(DEFAULT_SCHEDULE) }
      : isMemberDaysTrigger(type)
        ? { days: editor.recipe.trigger.config?.days ?? getNodeDef(type)?.config?.find((field) => field.key === 'days')?.defaultValue }
        : thresholdOf(type)
          ? { [TRIGGER_THRESHOLD_KEY]: thresholdOf(type).defaultValue }
          : undefined;
    editor.changingTrigger = false;
    editor.update({ trigger: { type, ...(config ? { config } : {}) }, steps: keep ? editor.recipe.steps : [] });
  }

  function setTriggerConfig(key, value, quiet = false) {
    editor.update({ ...editor.recipe, trigger: { ...editor.recipe.trigger, config: { ...editor.recipe.trigger.config, [key]: value } } }, quiet);
  }

  /** What has a single possible answer is filled in. */
  function defaultsFor(actionType) {
    const def = getAction(actionType);
    const values = {};
    if (!def) return values;
    const ENTITY = { member: 'Member', channel: 'Channel', message: 'Message' };
    for (const field of def.fields) {
      const entity = ENTITY[field.kind];
      if (entity) {
        const [token] = tokensOfType(editor.recipe.trigger.type, entity).filter((candidate) => candidate.root);
        if (token) values[field.key] = { from: 'context', path: token.path };
      }
      if (field.kind === 'number' && typeof field.defaultValue === 'number') {
        values[field.key] = { from: 'number', value: field.defaultValue };
      }
      if (field.option && typeof field.defaultValue === 'string') {
        values[field.key] = { from: 'text', template: field.defaultValue };
      }
    }
    return values;
  }

  function build(choice) {
    const id = newStepId();
    if (choice.kind === 'action') return { id, kind: 'action', action: choice.action, values: defaultsFor(choice.action) };
    if (choice.kind === 'wait') return { id, kind: 'wait', seconds: 60 };
    // For each member when the trigger names one, else for the whole server.
    if (choice.kind === 'cooldown') {
      const hasMember = contextTokens(editor.recipe.trigger.type).some((token) => token.root && token.path === 'member');
      return { id, kind: 'cooldown', seconds: 3600, scope: hasMember ? 'member' : 'guild' };
    }
    // A condition without a test says nothing: it starts with the first one.
    const [first] = availableConditions(editor.recipe.trigger.type);
    return {
      id,
      kind: 'condition',
      match: 'all',
      tests: first ? [{ id: newStepId('t'), condition: first.key, operator: first.defaultOperator }] : [],
      then: [],
      otherwise: [],
    };
  }

  function add(target, choice) {
    const step = build(choice);
    if (!target.parentId) {
      editor.update({ ...editor.recipe, steps: [...editor.recipe.steps, step] });
      return;
    }
    editor.update({
      ...editor.recipe,
      steps: editor.recipe.steps.map(function attach(current) {
        if (current.kind !== 'condition') return current;
        if (current.id === target.parentId) return { ...current, [target.branch]: [...current[target.branch], step] };
        return { ...current, then: current.then.map(attach), otherwise: current.otherwise.map(attach) };
      }),
    });
  }

  function replaceStep(updated, quiet = false) {
    editor.update({
      ...editor.recipe,
      steps: editor.recipe.steps.map(function walk(current) {
        if (current.id === updated.id) return updated;
        if (current.kind !== 'condition') return current;
        return { ...current, then: current.then.map(walk), otherwise: current.otherwise.map(walk) };
      }),
    }, quiet);
  }

  /** One more test in an « If » step. */
  function addTest(step) {
    const [first] = availableConditions(editor.recipe.trigger.type);
    if (!first) return;
    replaceStep({ ...step, tests: [...step.tests, { id: newStepId('t'), condition: first.key, operator: first.defaultOperator }] });
  }

  Object.assign(editor, { thresholdOf, pickTrigger, setTriggerConfig, add, replaceStep, addTest });
}
