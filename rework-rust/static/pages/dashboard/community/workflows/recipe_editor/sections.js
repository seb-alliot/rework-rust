// The two halves of a recipe: what starts it, then its steps.
import { getTrigger } from '../workflow_format/library.js';
import {
  TRIGGER_CHANNEL_FILTER_KEY,
  TRIGGER_EMOJI_FILTER_KEY,
  TRIGGER_BUTTON_FILTER_KEY,
  TRIGGER_MESSAGE_FILTER_KEY,
  TRIGGER_ROLE_FILTER_KEY,
  TRIGGER_THRESHOLD_KEY,
  getNodeDef,
  isMemberDaysTrigger,
} from '../workflow_format/catalog.js';
import { acceptsMoreSteps } from '../workflow_format/recipe.js';
import { el, icon, text } from '../dom.js';
import { channelFilterField, memberDaysField, reactionFilterFields, roleFilterField } from '../fields/filter_fields.js';
import { scheduleField } from '../fields/schedule_field.js';
import { funTriggerNotice, inviteTriggerNotice, reputationTriggerNotice } from '../fields/trigger_notices.js';
import { buttonFilterField, thresholdField } from '../milestone_fields.js';
import { moved } from './step_card.js';
import { triggerPicker } from './pickers.js';

export function addSections(editor) {
  function triggerSection() {
    const trigger = getTrigger(editor.recipe.trigger.type);
    const section = el('section', { class: 'wf-when' },
      el('div', { class: 'wf-when__head' },
        el('h3', { class: 'wf-label' }, text.wf_when),
        trigger && !editor.changingTrigger && el('button', { type: 'button', class: 'wf-link', onclick: () => { editor.changingTrigger = true; editor.render(); } }, text.wf_change)));
    if (!trigger || editor.changingTrigger) {
      section.append(triggerPicker(editor.recipe.trigger.type, editor.pickTrigger));
      return section;
    }
    const type = editor.recipe.trigger.type;
    const config = editor.recipe.trigger.config ?? {};
    const def = getNodeDef(type);
    const hasConfig = (key) => def?.config?.some((field) => field.key === key) ?? false;
    section.append(el('p', { class: 'wf-when__sentence' }, icon(trigger.icon, 15, 'wf-accent--green'), trigger.sentence));
    if (type === 'OnSchedule') {
      section.append(scheduleField({
        value: String(config.cron ?? ''),
        zone: editor.zone,
        rawMode: editor.rawSchedule,
        onRawMode: (raw) => { editor.rawSchedule = raw; editor.render(); },
        onChange: (cron, quiet) => editor.setTriggerConfig('cron', cron, quiet),
      }));
    }
    if (isMemberDaysTrigger(type)) {
      section.append(memberDaysField({ triggerType: type, value: config.days, onChange: (days, quiet) => editor.setTriggerConfig('days', days, quiet) }));
    }
    const threshold = editor.thresholdOf(type);
    if (threshold) {
      section.append(thresholdField({
        triggerType: type,
        value: config[TRIGGER_THRESHOLD_KEY],
        min: threshold.min,
        max: threshold.max,
        onChange: (value, quiet) => editor.setTriggerConfig(TRIGGER_THRESHOLD_KEY, value, quiet),
      }));
    }
    if (type === 'OnFunGameWon') {
      const slot = el('div');
      section.append(slot);
      funTriggerNotice(editor.api, editor.here).then((notice) => notice && slot.replaceWith(notice));
    }
    if (type === 'OnMemberInvited') section.append(inviteTriggerNotice(editor.here));
    if (type === 'OnReputationGiven' || type === 'OnReputationReceived') section.append(reputationTriggerNotice(editor.here));
    if (hasConfig(TRIGGER_CHANNEL_FILTER_KEY)) {
      section.append(channelFilterField({ value: config[TRIGGER_CHANNEL_FILTER_KEY], onChange: (ids) => editor.setTriggerConfig(TRIGGER_CHANNEL_FILTER_KEY, ids) }));
    }
    if (hasConfig(TRIGGER_ROLE_FILTER_KEY)) {
      section.append(roleFilterField({ value: config[TRIGGER_ROLE_FILTER_KEY], onChange: (ids) => editor.setTriggerConfig(TRIGGER_ROLE_FILTER_KEY, ids) }));
    }
    if (hasConfig(TRIGGER_MESSAGE_FILTER_KEY)) {
      section.append(reactionFilterFields({
        messages: config[TRIGGER_MESSAGE_FILTER_KEY],
        emojis: config[TRIGGER_EMOJI_FILTER_KEY],
        onChange: (key, value, quiet) => editor.setTriggerConfig(key === 'messages' ? TRIGGER_MESSAGE_FILTER_KEY : TRIGGER_EMOJI_FILTER_KEY, value, quiet),
      }));
    }
    if (hasConfig(TRIGGER_BUTTON_FILTER_KEY)) {
      section.append(buttonFilterField({
        value: config[TRIGGER_BUTTON_FILTER_KEY],
        onChange: (keys, quiet) => editor.setTriggerConfig(TRIGGER_BUTTON_FILTER_KEY, keys, quiet),
      }));
    }
    return section;
  }

  function stepsSection() {
    const problems = editor.problemsByStep();
    return el('section', { class: 'wf-then' },
      el('h3', { class: 'wf-label' }, text.wf_then),
      editor.recipe.steps.length === 0 && el('p', { class: 'wf-blank' }, text.wf_no_steps),
      editor.stepList(editor.recipe.steps, problems, {
        onStep: editor.replaceStep,
        onRemove: (id) => editor.update({ ...editor.recipe, steps: editor.recipe.steps.filter((step) => step.id !== id) }),
        onMove: (id, delta) => {
          const next = moved(editor.recipe.steps, id, delta);
          if (next) editor.update({ ...editor.recipe, steps: next });
        },
      }),
      acceptsMoreSteps(editor.recipe.steps)
        ? el('button', { type: 'button', class: 'wf-add', onclick: () => editor.pickStep({ parentId: null, branch: 'then' }) }, icon('plus', 13), text.wf_add_step)
        : el('p', { class: 'wf-closed' }, icon('info', 12), el('span', {}, text.wf_condition_closes)),
    );
  }

  Object.assign(editor, { triggerSection, stepsSection });
}
