// The level of the moderation: each one picked is played again beside.
import { moderationSim } from 'kotbo/onboarding-moderation-sim';
import { saveModeration } from 'kotbo/onboarding-quick-setup';
import { celebrateStep } from 'kotbo/onboarding-rewards';
import { saveInBackground } from 'kotbo/onboarding-saves';
import { onScreen } from 'kotbo/onboarding-screens';
import { setup, wizard } from 'kotbo/onboarding-wizard';

onScreen('moderation', (root) => {
  const { usualLevel } = root.querySelector('[data-usual-level]').dataset;
  const sim = moderationSim(root);
  const picked = () => wizard.answers.moderation ?? usualLevel;

  return {
    redraw() {
      for (const card of root.querySelectorAll('[data-picks]')) card.setAttribute('aria-pressed', String(card.dataset.picks === picked()));
      sim.play(picked());
    },
    actions: {
      picks: ({ dataset: { picks } }) => wizard.answer({ moderation: picks }),
      continues() {
        const level = picked();
        saveInBackground('moderation', () => saveModeration(level), setup.said.onb_moderation_save_failed);
        celebrateStep();
        wizard.next();
      },
    },
  };
});
