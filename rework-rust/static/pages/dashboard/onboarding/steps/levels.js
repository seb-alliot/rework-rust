// How fast the levels go up, and the roles they give. The preview is what the bot will
// say when a level is reached.
import { notices } from 'kotbo/notices';
import { drawPreview } from 'kotbo/onboarding-live-preview';
import { celebrateStep } from 'kotbo/onboarding-rewards';
import { attempt, filled, onScreen } from 'kotbo/onboarding-screens';
import { sendForm } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';

const USUAL_COLOR = '#5865F2';

onScreen('levels', (root) => {
  const box = root.querySelector('[data-levels]');
  const { rhythms, usualRhythm, ladders, usualCount, hasRoles } = JSON.parse(box.dataset.levels);
  const said = JSON.parse(box.dataset.said);
  const form = root.querySelector('#onboarding-levels');
  const selects = [...form.elements].filter((field) => field.matches('select'));
  // Without a role to give, there is nothing to pick from.
  const picked = { roles: hasRoles ? 'existing' : 'create', ladder: 'metals', count: usualCount };

  const answers = () => ({ rhythm: wizard.answers.rhythm ?? usualRhythm, ...picked });

  /** The role given at the first level, if there is one. */
  function firstRole(tiers) {
    if (picked.roles === 'create') return tiers[0].name;
    return selects[0]?.value ? selects[0].selectedOptions[0].text.replace(/^@/, '') : null;
  }

  function row({ level, color, name }) {
    const line = root.querySelector('template[data-tier]').content.cloneNode(true);
    line.querySelector('[data-level]').textContent = level;
    line.querySelector('[data-color]').style.backgroundColor = color;
    line.querySelector('[data-name]').textContent = name;
    return line;
  }

  function redraw() {
    const now = answers();
    for (const group of root.querySelectorAll('[data-group]')) {
      for (const card of group.querySelectorAll('[data-picks]')) card.setAttribute('aria-pressed', String(card.dataset.picks === now[group.dataset.group]));
    }
    for (const button of root.querySelectorAll('[data-count]')) button.setAttribute('aria-checked', String(Number(button.dataset.count) === now.count));
    for (const part of root.querySelectorAll('[data-when]')) part.hidden = part.dataset.when !== now.roles;

    const tiers = ladders[now.ladder][now.count];
    root.querySelector('[data-range]').textContent = filled(said.obx_lv_range, { from: tiers[0].level, to: tiers.at(-1).level });
    root.querySelector('[data-tiers]').replaceChildren(...tiers.map(row));

    const { xpMin, xpMax, vocalXpPerMin, cooldownSeconds } = rhythms.find(({ key }) => key === now.rhythm) ?? rhythms[1];
    const role = firstRole(tiers);
    drawPreview(root, {
      color: wizard.answers.panelColor ?? USUAL_COLOR,
      title: filled(said.obx_lv_preview_title, { level: tiers[0].level }),
      text: said.obx_lv_preview_desc,
      fields: [
        { name: `⚡ ${said.obx_lv_gain_msg}`, value: filled(said.obx_lv_gain_msg_value, { min: xpMin, max: xpMax }) },
        { name: `🎧 ${said.obx_lv_gain_voice}`, value: filled(said.obx_lv_gain_voice_value, { xp: vocalXpPerMin }) },
        ...(role ? [{ name: `🏅 ${said.obx_lv_role_unlocked}`, role }] : []),
      ],
      note: filled(said.obx_lv_cooldown, { seconds: cooldownSeconds }),
    });
  }

  for (const select of selects) select.addEventListener('change', redraw);

  return {
    redraw,
    actions: {
      picks(card) {
        const { group } = card.closest('[data-group]').dataset;
        if (group === 'rhythm') {
          wizard.answer({ rhythm: card.dataset.picks });
          return;
        }
        picked[group] = card.dataset.picks;
        redraw();
      },
      counts({ dataset: { count } }) {
        picked.count = Number(count);
        redraw();
      },
      applies: () => attempt(async () => {
        for (const [name, value] of Object.entries(answers())) form.elements[name].value = value;
        const { notes } = await sendForm(form);
        for (const note of notes) notices.info(note);
        celebrateStep();
        wizard.complete('levels');
      }, said.onb_levels_save_failed),
    },
  };
});
