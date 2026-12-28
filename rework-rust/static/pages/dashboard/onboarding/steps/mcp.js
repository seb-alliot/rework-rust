// The key of an AI assistant. It is shown once and stays in the screen: neither the
// answers of the setup nor the browser keep it.
import { notices } from 'kotbo/notices';
import { celebratePhase, celebrateStep } from 'kotbo/onboarding-rewards';
import { attempt, onScreen } from 'kotbo/onboarding-screens';
import { sendForm } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';

const SAYS_COPIED = 1800;

onScreen('mcp', (root) => {
  const box = root.querySelector('[data-mcp]');
  const { permissions, usualScope } = JSON.parse(box.dataset.mcp);
  const said = JSON.parse(box.dataset.said);
  const form = root.querySelector('#onboarding-mcp');
  let isMade = false;

  const scope = () => (permissions[wizard.answers.mcpScope] ? wizard.answers.mcpScope : usualScope);

  function redraw() {
    for (const card of root.querySelectorAll('[data-picks]')) card.setAttribute('aria-pressed', String(card.dataset.picks === scope()));
    for (const part of root.querySelectorAll('[data-when]')) part.hidden = (part.dataset.when === 'made') !== isMade;
  }

  /** Says it on the button for a moment. */
  function sayCopied(button) {
    const [usual, copied] = button.children;
    const show = (isCopied) => {
      usual.hidden = isCopied;
      copied.hidden = !isCopied;
    };
    show(true);
    setTimeout(show, SAYS_COPIED, false);
  }

  return {
    redraw,
    actions: {
      picks: ({ dataset: { picks } }) => wizard.answer({ mcpScope: picks }),
      creates: () => attempt(async () => {
        form.elements.permissions.value = permissions[scope()];
        await sendForm(form);
        isMade = true;
        wizard.answer({ mcpScope: scope() });
        celebratePhase();
      }, said.onb_mcp_key_create_failed),
      async copies(button) {
        try {
          await navigator.clipboard.writeText(button.parentElement.querySelector('code').textContent.trim());
          sayCopied(button);
          celebrateStep();
        } catch {
          notices.info(said.onb_mcp_copy_failed);
        }
      },
      continues: () => wizard.complete('mcp'),
    },
  };
});
