// The quests that come back every day or every week. Each has its form on the screen;
// those that are picked are sent while the next step opens.
import { drawPreview } from 'kotbo/onboarding-live-preview';
import { celebrateStep } from 'kotbo/onboarding-rewards';
import { keepForm, saveInBackground } from 'kotbo/onboarding-saves';
import { filled, onScreen } from 'kotbo/onboarding-screens';
import { sendForm } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';

const USUAL_COLOR = '#8B5CF6';
const MOST_SHOWN = 4;

onScreen('animation', (root) => {
  const box = root.querySelector('[data-quests]');
  const { quests, usualCurrency } = JSON.parse(box.dataset.quests);
  const said = JSON.parse(box.dataset.said);

  const picked = () => wizard.answers.questKeys ?? quests.filter(({ isUsual }) => isUsual).map(({ key }) => key);
  const chosen = () => quests.filter(({ key }) => picked().includes(key));

  function redraw() {
    const some = chosen();
    for (const card of root.querySelectorAll('[data-toggles]')) {
      card.setAttribute('aria-pressed', String(some.some(({ key }) => key === card.dataset.toggles)));
    }
    root.querySelector('[data-count]').textContent = some.length
      ? filled(said.onb_quests_selected, { count: some.length })
      : said.onb_quests_empty;
    drawPreview(root, {
      color: wizard.answers.panelColor ?? USUAL_COLOR,
      text: filled(said.onb_quests_preview_progress, { done: 1, total: Math.max(1, some.length) }),
      // The first one is shown as done.
      fields: some.slice(0, MOST_SHOWN).map(({ name, emoji, value }, at) => ({ name: `${at ? emoji : '✅'} ${name}`, value })),
      note: filled(said.onb_quests_reward_note, { currency: wizard.answers.currencyName ?? usualCurrency }),
    });
  }

  function applies() {
    const some = chosen();
    if (!some.length) {
      wizard.complete('animation');
      return;
    }
    wizard.answer({ questKeys: picked() });
    const left = some.map(({ key }) => keepForm(root.querySelector(`#quest-${key}`)));
    // Tried again, it goes on from the one that failed: the others would be made twice.
    saveInBackground('animation', async () => {
      while (left.length) {
        await sendForm(left[0]);
        left.shift().remove();
      }
    }, said.onb_quests_save_failed);
    celebrateStep();
    wizard.next();
  }

  return {
    redraw,
    actions: {
      toggles({ dataset: { toggles } }) {
        const keys = picked();
        wizard.answer({ questKeys: keys.includes(toggles) ? keys.filter((key) => key !== toggles) : [...keys, toggles] });
      },
      applies,
    },
  };
});
