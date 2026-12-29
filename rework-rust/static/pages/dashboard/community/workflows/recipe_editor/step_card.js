// `StepCard.svelte`, nested steps included.
import { getAction, getCondition } from '../workflow_format/library.js';
import {
  COOLDOWN_SCOPES,
  COOLDOWN_SCOPE_LABELS,
  MAX_VARIABLE_NAME_LENGTH,
  isCooldownScope,
} from '../workflow_format/catalog.js';
import { acceptsMoreSteps, movableSteps } from '../workflow_format/recipe.js';
import { el, icon, text } from '../dom.js';
import { messagePreview } from '../fields/message_preview.js';
import { valueField } from '../fields/value_field.js';
import { DURATION_UNITS, UNIT_LABELS, splitDuration, toSeconds } from './durations.js';

/** The actions whose step shows what Discord will display. */
const PREVIEWED_ACTIONS = new Set(['SendMessage', 'SendEmbed', 'KeepMessage']);

/** A field that holds a message, which the AI can help to write. */
const isMessage = ({ key }) => key === 'text' || key === 'description';

/** A sentence with holes, cut into words and fields. */
function parts(sentence) {
  return sentence
    .split(/(\{[a-zA-Z0-9_]+\})/)
    .filter((piece) => piece !== '')
    .map((piece) => (piece.startsWith('{') ? { field: piece.slice(1, -1) } : { text: piece }));
}

export function moved(list, id, delta) {
  const copy = [...list];
  const index = copy.findIndex((entry) => entry.id === id);
  const target = index + delta;
  if (index < 0 || target < 0 || target >= copy.length) return null;
  const [entry] = copy.splice(index, 1);
  copy.splice(target, 0, entry);
  return copy;
}

export function addStepCards(editor) {
  function problemList(stepId, problems) {
    return el('div', { class: 'wf-problems', 'data-step-problems': stepId },
      problems.map((problem) => el('p', { class: 'wf-problem' }, icon('alert-triangle', 11), problem)));
  }

  function refreshProblems() {
    const map = editor.problemsByStep();
    for (const box of editor.host.querySelectorAll('[data-step-problems]')) {
      const problems = map.get(box.dataset.stepProblems) ?? [];
      box.replaceWith(problemList(box.dataset.stepProblems, problems));
      box.closest('.wf-step')?.classList.toggle('has-problems', problems.length > 0);
    }
  }

  /** `StepCard.svelte`, nested steps included. */
  function stepCard(step, { problems, canMoveUp, canMoveDown, onStep, onRemove, onMove }) {
    const own = problems.get(step.id) ?? [];
    const focused = editor.focusStepId !== null && step.id === editor.focusStepId;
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
              triggerType: editor.recipe.trigger.type,
              placeholder: field.placeholder,
              label: field.label,
              optional: field.optional,
              ai: isMessage(field),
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
              triggerType: editor.recipe.trigger.type,
              label: option.label,
              ai: isMessage(option),
              onChange: (value, quiet) => setValue(option.key, value, quiet),
            })));
        }
        if (PREVIEWED_ACTIONS.has(action.type)) {
          const shown = editor.previews.has(step.id);
          body.append(el('button', {
            type: 'button',
            class: 'wf-link',
            'aria-expanded': String(shown),
            onclick: () => {
              if (shown) editor.previews.delete(step.id);
              else editor.previews.add(step.id);
              editor.render();
            },
          }, icon(shown ? 'chevron-up' : 'chevron-down', 11), shown ? text.wf_preview_hide : text.wf_preview_show));
          if (shown) {
            body.append(el('div', { class: 'wf-preview' },
              messagePreview(step, editor.recipe.trigger.type, editor.guildName),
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
              triggerType: editor.recipe.trigger.type,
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
            ? el('button', { type: 'button', class: 'wf-add wf-add--small', onclick: () => editor.pickStep({ parentId: step.id, branch: branch.key }) }, icon('plus', 11), text.wf_add_step)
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
      return [card, el('button', { type: 'button', class: 'wf-add-test', onclick: () => editor.addTest(step) }, icon('plus', 10), text.wf_add_test)];
    });
  }

  Object.assign(editor, { refreshProblems, stepList });
}
