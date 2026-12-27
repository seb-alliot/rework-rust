// The editor in sentences: `RecipeEditor.svelte`, `StepCard.svelte`,
// `StepPicker.svelte` and `TriggerPicker.svelte`. It works on a recipe and only
// hands out a graph: the recipe is compiled again at each change, so the graph
// view, the checks and the save see exactly what the engine will run.
import {
  ACTION_GROUP_LABELS,
  TRIGGER_GROUP_LABELS,
  TRIGGER_LIBRARY,
  availableActions,
  availableConditions,
  contextTokens,
  getAction,
  getCondition,
  getTrigger,
  tokensOfType,
} from '../../../../shared/workflow/library.js';
import {
  COOLDOWN_SCOPES,
  COOLDOWN_SCOPE_LABELS,
  MAX_VARIABLE_NAME_LENGTH,
  TRIGGER_CHANNEL_FILTER_KEY,
  TRIGGER_EMOJI_FILTER_KEY,
  TRIGGER_BUTTON_FILTER_KEY,
  TRIGGER_MESSAGE_FILTER_KEY,
  TRIGGER_ROLE_FILTER_KEY,
  TRIGGER_THRESHOLD_KEY,
  getNodeDef,
  isCooldownScope,
  isMemberDaysTrigger,
  isNodeAvailable,
} from '../../../../shared/workflow/catalog.js';
import { isModulePaused } from '../../../../shared/workflow/modules.js';
import { DEFAULT_SCHEDULE, scheduleToCron } from '../../../../shared/workflow/cron.js';
import { compileRecipe, stepIdOfNode } from '../../../../shared/workflow/compile.js';
import { decompileGraph } from '../../../../shared/workflow/decompile.js';
import { validateGraph } from '../../../../shared/workflow/validate.js';
import { acceptsMoreSteps, movableSteps, newStepId } from '../../../../shared/workflow/recipe.js';
import { el, icon, matchesQuery, text } from './dom.js';
import { issueText } from './issue_text.js';
import {
  channelFilterField,
  funTriggerNotice,
  inviteTriggerNotice,
  memberDaysField,
  messagePreview,
  reactionFilterFields,
  reputationTriggerNotice,
  roleFilterField,
  scheduleField,
  valueField,
} from './fields.js';
import { buttonFilterField, thresholdField } from './milestone_fields.js';

/** `OFFERED_TRIGGERS` of `workflowAvailability.ts`: none of a paused module. */
const OFFERED_TRIGGERS = TRIGGER_LIBRARY.filter((trigger) => isNodeAvailable(trigger.type, isModulePaused));

/** `durationUnits.ts`: a duration said in « 2 hours », kept in seconds. */
const DURATION_UNITS = [
  { unit: 'seconds', seconds: 1 },
  { unit: 'minutes', seconds: 60 },
  { unit: 'hours', seconds: 3600 },
  { unit: 'days', seconds: 86_400 },
];

const UNIT_LABELS = () => ({
  seconds: text.wf_unit_seconds,
  minutes: text.wf_unit_minutes,
  hours: text.wf_unit_hours,
  days: text.wf_unit_days,
});

function splitDuration(seconds) {
  const fitting = [...DURATION_UNITS].reverse().find((entry) => seconds >= entry.seconds && seconds % entry.seconds === 0);
  const unit = fitting ?? DURATION_UNITS[0];
  return { amount: seconds / unit.seconds, unit: unit.unit };
}

function toSeconds(amount, unit) {
  const size = DURATION_UNITS.find((entry) => entry.unit === unit)?.seconds ?? 1;
  return Math.max(1, Math.round(amount * size));
}

/** The actions whose step shows what Discord will display. */
const PREVIEWED_ACTIONS = new Set(['SendMessage', 'SendEmbed', 'KeepMessage']);

/** A sentence with holes, cut into words and fields. */
function parts(sentence) {
  return sentence
    .split(/(\{[a-zA-Z0-9_]+\})/)
    .filter((piece) => piece !== '')
    .map((piece) => (piece.startsWith('{') ? { field: piece.slice(1, -1) } : { text: piece }));
}

function moved(list, id, delta) {
  const copy = [...list];
  const index = copy.findIndex((entry) => entry.id === id);
  const target = index + delta;
  if (index < 0 || target < 0 || target >= copy.length) return null;
  const [entry] = copy.splice(index, 1);
  copy.splice(target, 0, entry);
  return copy;
}

/**
 * Draws the editor in `host`. `onChange(graph, issues)` follows each change,
 * `onUnsupported()` says the graph can't be read as sentences.
 */
export function recipeEditor(host, { graph, focusNodeId = null, api, here, zone, guildName, onChange, onUnsupported }) {
  let recipe = { trigger: { type: '' }, steps: [] };
  let changingTrigger = false;
  let rawSchedule = false;
  const previews = new Set();
  const focusStepId = focusNodeId ? stepIdOfNode(focusNodeId) : null;
  let scrolled = false;

  // ── Reading the graph ──────────────────────────────────────────────────
  if (graph.nodes.length === 0) {
    changingTrigger = true;
  } else {
    const read = decompileGraph(graph);
    // A trigger unknown to the library would show the picker in place of the
    // steps, and any click on it would erase them.
    if (!read || !getTrigger(read.trigger.type)) {
      onUnsupported?.();
      return { destroy() {} };
    }
    recipe = read;
    // A template comes with fields left empty on purpose: its checks go up at
    // once, or saving would look possible before the first change.
    onChange(graph, validateGraph(graph));
  }

  const issuesOf = () => (recipe.trigger.type ? validateGraph(compileRecipe(recipe)) : []);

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
    const compiled = compileRecipe(recipe);
    onChange(compiled, validateGraph(compiled));
  }

  /** `quiet` while one types: the problems are refreshed, the fields kept. */
  function update(next, quiet = false) {
    recipe = next;
    publish();
    if (quiet) refreshProblems();
    else render();
  }

  // ── Trigger ────────────────────────────────────────────────────────────
  /** The milestone of a trigger, if it has one. */
  const thresholdOf = (type) => getNodeDef(type)?.config?.find((field) => field.key === TRIGGER_THRESHOLD_KEY);

  function pickTrigger(type) {
    // Another trigger gives another context: the steps would point at nothing,
    // so they go, unless there are none or the trigger stays.
    const keep = recipe.trigger.type === type || recipe.steps.length === 0;
    const config = type === 'OnSchedule'
      ? { cron: recipe.trigger.config?.cron ?? scheduleToCron(DEFAULT_SCHEDULE) }
      : isMemberDaysTrigger(type)
        ? { days: recipe.trigger.config?.days ?? getNodeDef(type)?.config?.find((field) => field.key === 'days')?.defaultValue }
        : thresholdOf(type)
          ? { [TRIGGER_THRESHOLD_KEY]: thresholdOf(type).defaultValue }
          : undefined;
    changingTrigger = false;
    update({ trigger: { type, ...(config ? { config } : {}) }, steps: keep ? recipe.steps : [] });
  }

  function setTriggerConfig(key, value, quiet = false) {
    update({ ...recipe, trigger: { ...recipe.trigger, config: { ...recipe.trigger.config, [key]: value } } }, quiet);
  }

  // ── Steps ──────────────────────────────────────────────────────────────
  /** What has a single possible answer is filled in. */
  function defaultsFor(actionType) {
    const def = getAction(actionType);
    const values = {};
    if (!def) return values;
    const ENTITY = { member: 'Member', channel: 'Channel', message: 'Message' };
    for (const field of def.fields) {
      const entity = ENTITY[field.kind];
      if (entity) {
        const [token] = tokensOfType(recipe.trigger.type, entity).filter((candidate) => candidate.root);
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
      const hasMember = contextTokens(recipe.trigger.type).some((token) => token.root && token.path === 'member');
      return { id, kind: 'cooldown', seconds: 3600, scope: hasMember ? 'member' : 'guild' };
    }
    // A condition without a test says nothing: it starts with the first one.
    const [first] = availableConditions(recipe.trigger.type);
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
      update({ ...recipe, steps: [...recipe.steps, step] });
      return;
    }
    update({
      ...recipe,
      steps: recipe.steps.map(function attach(current) {
        if (current.kind !== 'condition') return current;
        if (current.id === target.parentId) return { ...current, [target.branch]: [...current[target.branch], step] };
        return { ...current, then: current.then.map(attach), otherwise: current.otherwise.map(attach) };
      }),
    });
  }

  function replaceStep(updated, quiet = false) {
    update({
      ...recipe,
      steps: recipe.steps.map(function walk(current) {
        if (current.id === updated.id) return updated;
        if (current.kind !== 'condition') return current;
        return { ...current, then: current.then.map(walk), otherwise: current.otherwise.map(walk) };
      }),
    }, quiet);
  }

  /** One more test in an « If » step. */
  function addTest(step) {
    const [first] = availableConditions(recipe.trigger.type);
    if (!first) return;
    replaceStep({ ...step, tests: [...step.tests, { id: newStepId('t'), condition: first.key, operator: first.defaultOperator }] });
  }

  // ── Drawing ────────────────────────────────────────────────────────────
  function problemList(stepId, problems) {
    return el('div', { class: 'wf-problems', 'data-step-problems': stepId },
      problems.map((problem) => el('p', { class: 'wf-problem' }, icon('alert-triangle', 11), problem)));
  }

  function refreshProblems() {
    const map = problemsByStep();
    for (const box of host.querySelectorAll('[data-step-problems]')) {
      const problems = map.get(box.dataset.stepProblems) ?? [];
      box.replaceWith(problemList(box.dataset.stepProblems, problems));
      box.closest('.wf-step')?.classList.toggle('has-problems', problems.length > 0);
    }
  }

  /** `StepCard.svelte`, nested steps included. */
  function stepCard(step, { problems, canMoveUp, canMoveDown, onStep, onRemove, onMove }) {
    const own = problems.get(step.id) ?? [];
    const focused = focusStepId !== null && step.id === focusStepId;
    const body = el('div', { class: 'wf-step__body' });
    const setValue = (key, value, quiet) => onStep({ ...step, values: { ...step.values, [key]: value } }, quiet);

    if (step.kind === 'action') {
      const action = getAction(step.action);
      if (action) {
        body.append(el('div', { class: 'wf-sentence' },
          icon(action.icon, 14, 'wf-accent'),
          parts(action.sentence).map((piece) => {
            if (piece.text) return el('span', { class: 'wf-sentence__words' }, piece.text);
            const field = action.fields.find((each) => each.key === piece.field);
            return field && valueField({
              kind: field.kind,
              value: step.values[field.key],
              triggerType: recipe.trigger.type,
              placeholder: field.placeholder,
              label: field.label,
              optional: field.optional,
              onChange: (value, quiet) => setValue(field.key, value, quiet),
            });
          })));
        // Settings already in the sentence aren't repeated below it.
        for (const option of action.fields.filter((field) => field.option && !action.sentence.includes(`{${field.key}}`))) {
          body.append(el('div', { class: 'wf-option' },
            el('span', {}, option.label),
            valueField({
              kind: option.kind,
              value: step.values[option.key],
              triggerType: recipe.trigger.type,
              label: option.label,
              onChange: (value, quiet) => setValue(option.key, value, quiet),
            })));
        }
        if (PREVIEWED_ACTIONS.has(action.type)) {
          const shown = previews.has(step.id);
          body.append(el('button', {
            type: 'button',
            class: 'wf-link',
            'aria-expanded': String(shown),
            onclick: () => {
              if (shown) previews.delete(step.id);
              else previews.add(step.id);
              render();
            },
          }, icon(shown ? 'chevron-up' : 'chevron-down', 11), shown ? text.wf_preview_hide : text.wf_preview_show));
          if (shown) {
            body.append(el('div', { class: 'wf-preview' },
              messagePreview(step, recipe.trigger.type, guildName),
              el('p', { class: 'wf-small wf-quiet' }, text.wf_preview_hint)));
          }
        }
      }
    } else if (step.kind === 'wait') {
      const seconds = el('input', { type: 'number', min: 1, class: 'input input--sm wf-narrow', 'aria-label': text.wf_wait_seconds, value: step.seconds });
      seconds.addEventListener('input', () => onStep({ ...step, seconds: Math.max(1, Number(seconds.value)) }, true));
      body.append(el('div', { class: 'wf-sentence' },
        icon('clock', 14, 'wf-accent--sky'),
        el('span', { class: 'wf-sentence__words' }, text.wf_wait_prefix),
        seconds,
        el('span', { class: 'wf-sentence__words' }, text.wf_wait_suffix)));
    } else if (step.kind === 'cooldown') {
      const duration = splitDuration(step.seconds);
      const amount = el('input', { type: 'number', min: 1, class: 'input input--sm wf-narrow', 'aria-label': text.wf_cooldown_amount, value: duration.amount });
      const unit = el('select', { class: 'input input--sm', 'aria-label': text.wf_cooldown_unit },
        DURATION_UNITS.map((entry) => el('option', { value: entry.unit }, UNIT_LABELS()[entry.unit])));
      unit.value = duration.unit;
      // The unit stays the one shown while one types: 90 minutes isn't 1.5 hours.
      amount.addEventListener('input', () => onStep({ ...step, seconds: toSeconds(Number(amount.value), unit.value) }, true));
      unit.addEventListener('change', () => onStep({ ...step, seconds: toSeconds(Number(amount.value), unit.value) }));
      const scope = el('select', { class: 'input input--sm', 'aria-label': text.wf_cooldown_scope },
        COOLDOWN_SCOPES.map((each) => el('option', { value: each }, COOLDOWN_SCOPE_LABELS[each])));
      scope.value = step.scope;
      scope.addEventListener('change', () => {
        if (isCooldownScope(scope.value)) onStep({ ...step, scope: scope.value });
      });
      body.append(
        el('div', { class: 'wf-sentence' },
          icon('hourglass', 14, 'wf-accent'),
          el('span', { class: 'wf-sentence__words' }, text.wf_cooldown_prefix),
          amount, unit,
          el('span', { class: 'wf-sentence__words' }, text.wf_cooldown_for),
          scope),
        el('p', { class: 'wf-small wf-quiet' }, text.wf_cooldown_hint),
      );
    } else if (step.kind === 'condition') {
      const updateTest = (id, patch, quiet = false) => onStep({ ...step, tests: step.tests.map((test) => (test.id === id ? { ...test, ...patch } : test)) }, quiet);
      const head = el('div', { class: 'wf-sentence' }, icon('git-branch', 14, 'wf-accent--amber'), el('strong', {}, text.wf_if));
      if (step.tests.length > 1) {
        const match = el('select', { class: 'input input--sm', 'aria-label': text.wf_match_mode },
          el('option', { value: 'all' }, text.wf_match_all),
          el('option', { value: 'any' }, text.wf_match_any));
        match.value = step.match;
        match.addEventListener('change', () => onStep({ ...step, match: match.value }));
        head.append(match);
      }
      body.append(head);
      for (const test of step.tests) {
        const def = getCondition(test.condition);
        if (!def) continue;
        const line = el('div', { class: 'wf-sentence wf-test' });
        for (const piece of parts(test.negate ? def.negativeSentence : def.sentence)) {
          if (piece.text) {
            line.append(el('span', { class: 'wf-sentence__words' }, piece.text));
          } else if (piece.field === 'operator' && def.operators) {
            const operator = el('select', { class: 'input input--sm', 'aria-label': text.wf_operator },
              def.operators.map((each) => el('option', { value: each.value }, each.label)));
            operator.value = test.operator ?? def.defaultOperator;
            operator.addEventListener('change', () => updateTest(test.id, { operator: operator.value }));
            line.append(operator);
          } else if (piece.field === 'name') {
            const name = el('input', {
              type: 'text', class: 'input input--sm wf-name', maxlength: MAX_VARIABLE_NAME_LENGTH,
              placeholder: text.wf_variable_placeholder, 'aria-label': text.wf_variable_name, value: test.name ?? '',
            });
            name.addEventListener('input', () => updateTest(test.id, { name: name.value }, true));
            line.append(name);
          } else if (piece.field === 'value' && def.valueKind) {
            line.append(valueField({
              kind: def.valueKind,
              value: test.value,
              label: text.wf_test_value,
              triggerType: recipe.trigger.type,
              onChange: (value, quiet) => updateTest(test.id, { value }, quiet),
            }));
          }
        }
        line.append(
          el('button', {
            type: 'button',
            class: `wf-invert${test.negate ? ' is-on' : ''}`,
            title: text.wf_invert_title,
            onclick: () => updateTest(test.id, { negate: !test.negate }),
          }, text.wf_invert),
          el('button', {
            type: 'button',
            class: 'wf-icon-button wf-icon-button--danger',
            'aria-label': text.wf_remove_test,
            onclick: () => onStep({ ...step, tests: step.tests.filter((each) => each.id !== test.id) }),
          }, icon('trash', 12)),
        );
        body.append(line);
      }
    }
    body.append(problemList(step.id, own));

    const card = el('article', {
      class: `wf-step wf-step--${step.kind}${focused ? ' is-focused' : ''}${own.length > 0 ? ' has-problems' : ''}`,
      'data-step': step.id,
    },
    el('div', { class: 'wf-step__row' },
      body,
      el('div', { class: 'wf-step__tools' },
        el('button', { type: 'button', class: 'wf-icon-button', disabled: !canMoveUp, 'aria-label': text.wf_move_up, onclick: () => onMove(step.id, -1) }, icon('chevron-up', 13)),
        el('button', { type: 'button', class: 'wf-icon-button', disabled: !canMoveDown, 'aria-label': text.wf_move_down, onclick: () => onMove(step.id, 1) }, icon('chevron-down', 13)),
        el('button', { type: 'button', class: 'wf-icon-button wf-icon-button--danger', 'aria-label': text.wf_remove_step, onclick: () => onRemove(step.id) }, icon('trash', 13)),
      )));

    if (step.kind === 'condition') {
      const setBranch = (branch, steps, quiet = false) => onStep({ ...step, [branch]: steps }, quiet);
      for (const branch of [{ key: 'then', label: text.wf_then }, { key: 'otherwise', label: text.wf_else }]) {
        const list = step[branch.key];
        card.append(el('div', { class: 'wf-branch' },
          el('p', { class: 'wf-branch__title' }, branch.label),
          stepList(list, problems, {
            onStep: (updated, quiet) => setBranch(branch.key, list.map((child) => (child.id === updated.id ? updated : child)), quiet),
            onRemove: (id) => setBranch(branch.key, list.filter((child) => child.id !== id)),
            onMove: (id, delta) => {
              const next = moved(list, id, delta);
              if (next) setBranch(branch.key, next);
            },
          }),
          acceptsMoreSteps(list)
            ? el('button', { type: 'button', class: 'wf-add wf-add--small', onclick: () => pickStep({ parentId: step.id, branch: branch.key }) }, icon('plus', 11), text.wf_add_step)
            : el('p', { class: 'wf-small wf-quiet' }, text.wf_condition_closes),
        ));
      }
    }
    return card;
  }

  /** Steps of a list, each « If » followed by its « add a test ». */
  function stepList(steps, problems, { onStep, onRemove, onMove }) {
    return steps.flatMap((step, index) => {
      const movable = movableSteps(steps, index);
      const card = stepCard(step, { problems, canMoveUp: movable.up, canMoveDown: movable.down, onStep, onRemove, onMove });
      if (step.kind !== 'condition') return [card];
      return [card, el('button', { type: 'button', class: 'wf-add-test', onclick: () => addTest(step) }, icon('plus', 10), text.wf_add_test)];
    });
  }

  function triggerSection() {
    const trigger = getTrigger(recipe.trigger.type);
    const section = el('section', { class: 'wf-when' },
      el('div', { class: 'wf-when__head' },
        el('h3', { class: 'wf-label' }, text.wf_when),
        trigger && !changingTrigger && el('button', { type: 'button', class: 'wf-link', onclick: () => { changingTrigger = true; render(); } }, text.wf_change)));
    if (!trigger || changingTrigger) {
      section.append(triggerPicker(recipe.trigger.type, pickTrigger));
      return section;
    }
    const type = recipe.trigger.type;
    const config = recipe.trigger.config ?? {};
    const def = getNodeDef(type);
    const hasConfig = (key) => def?.config?.some((field) => field.key === key) ?? false;
    section.append(el('p', { class: 'wf-when__sentence' }, icon(trigger.icon, 15, 'wf-accent--green'), trigger.sentence));
    if (type === 'OnSchedule') {
      section.append(scheduleField({
        value: String(config.cron ?? ''),
        zone,
        rawMode: rawSchedule,
        onRawMode: (raw) => { rawSchedule = raw; render(); },
        onChange: (cron, quiet) => setTriggerConfig('cron', cron, quiet),
      }));
    }
    if (isMemberDaysTrigger(type)) {
      section.append(memberDaysField({ triggerType: type, value: config.days, onChange: (days, quiet) => setTriggerConfig('days', days, quiet) }));
    }
    const threshold = thresholdOf(type);
    if (threshold) {
      section.append(thresholdField({
        triggerType: type,
        value: config[TRIGGER_THRESHOLD_KEY],
        min: threshold.min,
        max: threshold.max,
        onChange: (value, quiet) => setTriggerConfig(TRIGGER_THRESHOLD_KEY, value, quiet),
      }));
    }
    if (type === 'OnFunGameWon') {
      const slot = el('div');
      section.append(slot);
      funTriggerNotice(api, here).then((notice) => notice && slot.replaceWith(notice));
    }
    if (type === 'OnMemberInvited') section.append(inviteTriggerNotice(here));
    if (type === 'OnReputationGiven' || type === 'OnReputationReceived') section.append(reputationTriggerNotice(here));
    if (hasConfig(TRIGGER_CHANNEL_FILTER_KEY)) {
      section.append(channelFilterField({ value: config[TRIGGER_CHANNEL_FILTER_KEY], onChange: (ids) => setTriggerConfig(TRIGGER_CHANNEL_FILTER_KEY, ids) }));
    }
    if (hasConfig(TRIGGER_ROLE_FILTER_KEY)) {
      section.append(roleFilterField({ value: config[TRIGGER_ROLE_FILTER_KEY], onChange: (ids) => setTriggerConfig(TRIGGER_ROLE_FILTER_KEY, ids) }));
    }
    if (hasConfig(TRIGGER_MESSAGE_FILTER_KEY)) {
      section.append(reactionFilterFields({
        messages: config[TRIGGER_MESSAGE_FILTER_KEY],
        emojis: config[TRIGGER_EMOJI_FILTER_KEY],
        onChange: (key, value, quiet) => setTriggerConfig(key === 'messages' ? TRIGGER_MESSAGE_FILTER_KEY : TRIGGER_EMOJI_FILTER_KEY, value, quiet),
      }));
    }
    if (hasConfig(TRIGGER_BUTTON_FILTER_KEY)) {
      section.append(buttonFilterField({
        value: config[TRIGGER_BUTTON_FILTER_KEY],
        onChange: (keys, quiet) => setTriggerConfig(TRIGGER_BUTTON_FILTER_KEY, keys, quiet),
      }));
    }
    return section;
  }

  function stepsSection() {
    const problems = problemsByStep();
    return el('section', { class: 'wf-then' },
      el('h3', { class: 'wf-label' }, text.wf_then),
      recipe.steps.length === 0 && el('p', { class: 'wf-blank' }, text.wf_no_steps),
      stepList(recipe.steps, problems, {
        onStep: replaceStep,
        onRemove: (id) => update({ ...recipe, steps: recipe.steps.filter((step) => step.id !== id) }),
        onMove: (id, delta) => {
          const next = moved(recipe.steps, id, delta);
          if (next) update({ ...recipe, steps: next });
        },
      }),
      acceptsMoreSteps(recipe.steps)
        ? el('button', { type: 'button', class: 'wf-add', onclick: () => pickStep({ parentId: null, branch: 'then' }) }, icon('plus', 13), text.wf_add_step)
        : el('p', { class: 'wf-closed' }, icon('info', 12), el('span', {}, text.wf_condition_closes)),
    );
  }

  function render() {
    const trigger = getTrigger(recipe.trigger.type);
    host.replaceChildren(el('div', { class: 'wf-recipe' },
      triggerSection(),
      trigger && !changingTrigger && stepsSection()));
    if (!scrolled && focusStepId) {
      scrolled = true;
      host.querySelector(`[data-step="${CSS.escape(focusStepId)}"]`)?.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }
  }

  // ── Pickers ────────────────────────────────────────────────────────────
  /** `StepPicker.svelte`: only what the trigger's context makes possible. */
  function pickStep(target) {
    const search = el('input', { type: 'text', class: 'input', placeholder: text.wf_search_action, 'aria-label': text.wf_search_action });
    const list = el('div', { class: 'wf-picker__groups' });
    const dialog = el('dialog', { class: 'wf-dialog', 'aria-label': text.wf_step_picker_title });
    const choose = (choice) => {
      dialog.close();
      add(target, choice);
    };
    const organise = (kind, iconName, tone, title, description) => el('button', { type: 'button', class: `wf-choice wf-choice--${tone}`, onclick: () => choose({ kind }) },
      el('span', { class: 'wf-choice__icon' }, icon(iconName, 14)),
      el('span', { class: 'wf-choice__text' }, el('span', { class: 'wf-strong' }, title), el('span', { class: 'wf-small wf-quiet' }, description)));
    const draw = () => {
      const actions = availableActions(recipe.trigger.type)
        .filter((action) => matchesQuery(search.value, [action.label, action.sentence, ACTION_GROUP_LABELS[action.group]]));
      const groups = [...new Set(actions.map((action) => action.group))];
      list.replaceChildren(
        ...groups.map((group) => el('section', { class: 'wf-picker__group' },
          el('h4', { class: 'wf-label' }, ACTION_GROUP_LABELS[group]),
          el('div', { class: 'wf-picker__grid' }, actions.filter((action) => action.group === group).map((action) => el('button', {
            type: 'button',
            class: 'wf-choice',
            onclick: () => choose({ kind: 'action', action: action.type }),
          }, el('span', { class: 'wf-choice__icon' }, icon(action.icon, 14)), el('span', { class: 'wf-strong' }, action.label)))))),
        el('section', { class: 'wf-picker__group wf-picker__group--organise' },
          el('h4', { class: 'wf-label' }, text.wf_group_organize),
          el('div', { class: 'wf-picker__grid' },
            organise('condition', 'git-branch', 'amber', text.wf_add_condition, text.wf_add_condition_desc),
            organise('wait', 'clock', 'sky', text.wf_add_wait, text.wf_add_wait_desc),
            organise('cooldown', 'hourglass', 'primary', text.wf_add_cooldown, text.wf_add_cooldown_desc))),
      );
    };
    search.addEventListener('input', draw);
    draw();
    dialog.append(
      el('div', { class: 'wf-dialog__head' },
        el('div', { class: 'wf-dialog__title' },
          el('h3', { class: 'wf-strong' }, text.wf_step_picker_title),
          el('button', { type: 'button', class: 'wf-icon-button', 'aria-label': text.wf_close, onclick: () => dialog.close() }, icon('x', 14))),
        search),
      list,
    );
    // A click beside the box closes it, as the overlay did.
    dialog.addEventListener('click', (event) => {
      if (event.target === dialog) dialog.close();
    });
    dialog.addEventListener('close', () => dialog.remove());
    document.body.append(dialog);
    dialog.showModal();
    search.focus();
  }

  render();
  return {
    destroy() {
      host.replaceChildren();
    },
  };
}

/** `TriggerPicker.svelte`: each card carries its sentence and an example. */
function triggerPicker(selected, onPick) {
  const search = el('input', { type: 'search', class: 'input', placeholder: text.wf_search_trigger, 'aria-label': text.wf_search_trigger });
  const list = el('div', { class: 'wf-picker__groups' });
  const draw = () => {
    const triggers = OFFERED_TRIGGERS.filter((trigger) => matchesQuery(search.value, [trigger.sentence, trigger.short, trigger.example, TRIGGER_GROUP_LABELS[trigger.group]]));
    const groups = [...new Set(triggers.map((trigger) => trigger.group))];
    list.replaceChildren(
      ...(triggers.length === 0 ? [el('p', { class: 'wf-blank' }, `${text.wf_no_result} · ${text.wf_try_other}`)] : []),
      ...groups.map((group) => el('section', { class: 'wf-picker__group' },
        el('h4', { class: 'wf-label' }, TRIGGER_GROUP_LABELS[group]),
        el('div', { class: 'wf-picker__grid wf-picker__grid--wide' }, triggers.filter((trigger) => trigger.group === group).map((trigger) => el('button', {
          type: 'button',
          class: `wf-choice wf-choice--trigger${selected === trigger.type ? ' is-on' : ''}`,
          onclick: () => onPick(trigger.type),
        },
        el('span', { class: 'wf-choice__icon' }, icon(trigger.icon, 15)),
        el('span', { class: 'wf-choice__text' }, el('span', { class: 'wf-strong' }, trigger.sentence), el('span', { class: 'wf-small wf-quiet' }, trigger.example))))))),
    );
  };
  search.addEventListener('input', draw);
  draw();
  return el('div', { class: 'wf-picker' }, search, list);
}

