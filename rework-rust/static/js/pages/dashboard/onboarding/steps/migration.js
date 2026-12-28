// What another bot left: the bots that are there, then what is taken over. All of it is
// ticked at first; what the member unticks holds for the visit.
import { celebratePhase } from 'kotbo/onboarding-rewards';
import { attempt, onScreen } from 'kotbo/onboarding-screens';
import { sendForm, server } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';

onScreen('migration', (root) => {
  const said = JSON.parse(root.querySelector('[data-findings]').dataset.said);
  const cards = [...root.querySelectorAll('[data-toggles]')];
  const form = root.querySelector('[data-takes-over]');
  const dropped = new Set();
  const kept = () => cards.map((card) => card.dataset.toggles).filter((key) => !dropped.has(key));

  function redraw() {
    for (const card of cards) card.setAttribute('aria-pressed', String(!dropped.has(card.dataset.toggles)));
    const isAnyKept = kept().length > 0;
    root.querySelector('[data-when-kept]').hidden = !isAnyKept;
    root.querySelector('[data-when-none-kept]').hidden = isAnyKept;
  }

  return {
    redraw,
    actions: {
      continues: () => wizard.complete('migration-bots'),
      passes: () => wizard.complete('migration-findings'),
      toggles({ dataset: { toggles } }) {
        if (!dropped.delete(toggles)) dropped.add(toggles);
        redraw();
      },
      'takes-over': () => attempt(async () => {
        for (const proposal of form.querySelectorAll('[name="keys"]')) proposal.disabled = dropped.has(proposal.value);
        // The server tells what the bot did, which isn't always all it was asked.
        const { applied } = await sendForm(form) ?? {};
        if (applied && root.isConnected) celebratePhase();
        // The structure would offer to make again what was just taken over.
        await server.refresh().catch((error) => console.warn(error));
        wizard.complete('migration-findings');
      }, said.onb_migration_apply_failed),
    },
  };
}, { isKept: true });
