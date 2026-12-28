// Who moderates: the roles of the server, or a hierarchy the bot makes, whose roles are
// then ticked like any other. The highest one ticked is the one the rights go with.
import { notices } from 'kotbo/notices';
import { channelPicker } from 'kotbo/onboarding-channel-picker';
import { celebrateStep } from 'kotbo/onboarding-rewards';
import { attempt, filled, onScreen } from 'kotbo/onboarding-screens';
import { sendForm } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';
import { applyComputedStyles } from 'kotbo/styles';

const MOST_COUNTED = 8;
/** Each role a little further in than the one above it, up to a point. */
const DEEPEST = 4;
const INDENT = 8;

onScreen('staff', (root) => {
  const box = root.querySelector('.staff');
  const said = JSON.parse(box.dataset.said);
  const suggested = JSON.parse(box.dataset.suggested);
  const list = root.querySelector('[data-staff-roles]');
  const picker = channelPicker(root, 'staffAlertChannelId');
  let poles = JSON.parse(box.dataset.usualPoles);
  let structure = 'founder';
  /** `null` until one is picked: a server without any role for its staff has none to
   * tick, and one that has some doesn't need others. */
  let chosenMode = null;

  const roleCards = () => [...list.querySelectorAll('[data-toggles]')];
  const mode = () => chosenMode ?? (suggested.length || wizard.answers.staffRoleIds?.length ? 'existing' : 'create');

  /** In the order of Discord, the highest first. */
  function selection() {
    const ids = wizard.answers.staffRoleIds ?? suggested;
    const cards = roleCards();
    // Discord didn't answer: what was picked before stays.
    if (!cards.length) return ids;
    return cards.map(({ dataset }) => dataset.toggles).filter((id) => ids.includes(id));
  }

  function press(group, isOn) {
    for (const card of group) card.setAttribute('aria-pressed', String(isOn(card.dataset)));
  }

  function drawLadder() {
    for (const ladder of root.querySelectorAll('[data-ladder]')) ladder.hidden = ladder.dataset.ladder !== structure;
    const rungs = [...root.querySelectorAll(`[data-ladder="${structure}"] [data-rung]`)];
    for (const rung of rungs) rung.hidden = rung.dataset.isPole !== undefined && !poles.includes(rung.dataset.rung);
    const shown = rungs.filter(({ hidden }) => !hidden);
    shown.forEach((rung, at) => { rung.style.paddingLeft = `${Math.min(at, DEEPEST) * INDENT}px`; });
    root.querySelector('[data-make-label]').textContent = filled(said.onb_staff_create_action, { count: shown.length });
  }

  function countedRole(card) {
    const line = root.querySelector('template[data-counted-role]').content.cloneNode(true);
    const color = card.querySelector('[data-role-color]')?.dataset.roleColor;
    if (color) line.querySelector('i').style.backgroundColor = color;
    line.querySelector('span').textContent = card.querySelector('.onboarding-toggle__label').textContent;
    return line;
  }

  function drawPicked() {
    const ids = selection();
    const cards = roleCards();
    press(cards, ({ toggles }) => ids.includes(toggles));
    const count = list.querySelector('[data-count-picked]');
    if (count) count.textContent = filled(said.onb_staff_selected, { count: ids.length });
    const counted = cards.filter(({ dataset }) => ids.includes(dataset.toggles)).slice(0, MOST_COUNTED);
    root.querySelector('[data-counted]').replaceChildren(...counted.map(countedRole));
    root.querySelector('[data-counts-none]').hidden = counted.length > 0;
  }

  function redraw() {
    const now = { mode: mode(), structure };
    for (const [name, picked] of Object.entries(now)) press(root.querySelectorAll(`[data-group="${name}"] [data-picks]`), ({ picks }) => picks === picked);
    for (const part of root.querySelectorAll('[data-when]')) part.hidden = part.dataset.when !== now.mode;
    press(root.querySelectorAll('[data-poles] [data-toggles]'), ({ toggles }) => poles.includes(toggles));
    drawLadder();
    drawPicked();
    picker.redraw();
  }

  const toggled = (ids, id) => (ids.includes(id) ? ids.filter((one) => one !== id) : [...ids, id]);

  return {
    redraw,
    actions: {
      picks(card) {
        if (card.closest('[data-group="mode"]')) chosenMode = card.dataset.picks;
        else structure = card.dataset.picks;
        redraw();
      },
      toggles(card) {
        const { toggles } = card.dataset;
        if (card.closest('[data-poles]')) {
          poles = toggled(poles, toggles);
          redraw();
        } else {
          wizard.answer({ staffRoleIds: toggled(selection(), toggles) });
        }
      },
      makes: () => attempt(async () => {
        const form = root.querySelector('#onboarding-roles');
        form.elements.structure.value = structure;
        form.elements.poles.value = poles.join(',');
        await sendForm(form);
        applyComputedStyles(list);
        const { ids, count_created: count, warnings } = JSON.parse(list.querySelector('[data-made]').dataset.made);
        for (const warning of warnings) notices.info(warning);
        chosenMode = 'existing';
        wizard.answer({ staffRoleIds: ids });
        notices.success(filled(said.onb_staff_created, { count }));
        celebrateStep();
      }, said.onb_staff_roles_create_failed),
      continues: () => attempt(async () => {
        const answers = { staffRoleIds: selection(), staffAlertChannelId: picker.value };
        const form = root.querySelector('#onboarding-staff');
        form.elements.moderatorRoleId.value = answers.staffRoleIds[0] ?? '';
        form.elements.sanctionAlertChannelId.value = answers.staffAlertChannelId;
        await sendForm(form);
        wizard.answer(answers);
        celebrateStep();
        wizard.complete('staff');
      }, said.onb_staff_save_failed),
    },
  };
});
