// The dialogs that pick a trigger or a step.
import {
  ACTION_GROUP_LABELS,
  TRIGGER_GROUP_LABELS,
  TRIGGER_LIBRARY,
  availableActions,
} from '../../../../../shared/workflow/library.js';
import { isNodeAvailable } from '../../../../../shared/workflow/catalog.js';
import { isModulePaused } from '../../../../../shared/workflow/modules.js';
import { el, icon, matchesQuery, text } from '../dom.js';

/** `OFFERED_TRIGGERS` of `workflowAvailability.ts`: none of a paused module. */
const OFFERED_TRIGGERS = TRIGGER_LIBRARY.filter((trigger) => isNodeAvailable(trigger.type, isModulePaused));

/** `TriggerPicker.svelte`: each card carries its sentence and an example. */
export function triggerPicker(selected, onPick) {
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

export function addPickers(editor) {
  /** `StepPicker.svelte`: only what the trigger's context makes possible. */
  function pickStep(target) {
    const search = el('input', { type: 'text', class: 'input', placeholder: text.wf_search_action, 'aria-label': text.wf_search_action });
    const list = el('div', { class: 'wf-picker__groups' });
    const dialog = el('dialog', { class: 'wf-dialog', 'aria-label': text.wf_step_picker_title });
    const choose = (choice) => {
      dialog.close();
      editor.add(target, choice);
    };
    const organise = (kind, iconName, tone, title, description) => el('button', { type: 'button', class: `wf-choice wf-choice--${tone}`, onclick: () => choose({ kind }) },
      el('span', { class: 'wf-choice__icon' }, icon(iconName, 14)),
      el('span', { class: 'wf-choice__text' }, el('span', { class: 'wf-strong' }, title), el('span', { class: 'wf-small wf-quiet' }, description)));
    const draw = () => {
      const actions = availableActions(editor.recipe.trigger.type)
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

  Object.assign(editor, { pickStep });
}
