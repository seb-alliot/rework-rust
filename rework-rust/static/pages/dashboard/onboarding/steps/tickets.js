// What the members write to the staff for, and the colour of the panels: the preview is
// the panel the structure is about to publish.
import { writeAsDiscord } from 'kotbo/onboarding-live-preview';
import { celebrateStep } from 'kotbo/onboarding-rewards';
import { attempt, onScreen } from 'kotbo/onboarding-screens';
import { sendForm } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';

onScreen('tickets', (root) => {
  const box = root.querySelector('[data-tickets]');
  const said = JSON.parse(box.dataset.said);
  const countKept = Number(box.dataset.countKept);
  const panel = root.querySelector('[data-panel]');
  const cards = [...root.querySelectorAll('[data-toggles]')];
  const buttons = [...panel.querySelectorAll('.discord-button-message-preview__button')];
  /** A server that has its reasons isn't given others; `null`: those usual for what the
   * server is for. */
  let picked = countKept ? [] : null;

  const color = () => wizard.answers.panelColor ?? box.dataset.usualColor;
  const isPicked = ({ dataset }) => (picked ? picked.includes(dataset.toggles) : dataset.themes.split(' ').includes(wizard.theme));
  const keys = () => cards.filter(isPicked).map(({ dataset }) => dataset.toggles);

  function redraw() {
    for (const card of cards) card.setAttribute('aria-pressed', String(isPicked(card)));
    for (const one of root.querySelectorAll('[data-color]')) one.setAttribute('aria-pressed', String(one.dataset.color === color()));

    panel.querySelector('.discord-embed-preview').style.setProperty('--embed-color', color());
    // Those of the server, then one for each card.
    cards.forEach((card, at) => {
      buttons[countKept + at].hidden = !isPicked(card) || card.dataset.isKept !== undefined;
    });
    const isEmpty = buttons.every(({ hidden }) => hidden);
    writeAsDiscord(panel.querySelector('.onboarding-embed__text'), isEmpty ? said.obx_tk_preview_empty : said.obx_tk_preview_desc);
  }

  return {
    redraw,
    actions: {
      toggles({ dataset: { toggles } }) {
        const now = keys();
        picked = now.includes(toggles) ? now.filter((key) => key !== toggles) : [...now, toggles];
        redraw();
      },
      colors: ({ dataset }) => wizard.answer({ panelColor: dataset.color }),
      continues: () => attempt(async () => {
        const form = root.querySelector('#onboarding-tickets');
        form.elements.color.value = color();
        form.elements.reasons.value = keys().join(',');
        await sendForm(form);
        celebrateStep();
        wizard.complete('tickets');
      }, said.onb_tickets_save_failed),
    },
  };
});
