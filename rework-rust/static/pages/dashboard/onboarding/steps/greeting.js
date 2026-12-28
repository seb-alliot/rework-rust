// The first message a newcomer reads, shown as they will read it.
import { notices } from 'kotbo/notices';
import { writeAsDiscord } from 'kotbo/onboarding-live-preview';
import { saveGreeting } from 'kotbo/onboarding-quick-setup';
import { celebrateStep } from 'kotbo/onboarding-rewards';
import { saveInBackground } from 'kotbo/onboarding-saves';
import { onScreen } from 'kotbo/onboarding-screens';
import { setup, wizard } from 'kotbo/onboarding-wizard';

/** Stands for the newcomer while the Markdown is read: their name may hold some. */
const NEWCOMER = '\u{E000}';

onScreen('greeting', (root) => {
  const { whyEmpty } = root.querySelector('[data-greeting]').dataset;
  const field = root.querySelector('#welcome-message');
  const shown = root.querySelector('[data-greeting-shown]');
  const main = root.querySelector('[data-does="continues"]');
  const isEmpty = () => !field.value.trim();

  function mention() {
    return Object.assign(document.createElement('b'), { className: 'onboarding-embed__mention', textContent: `@${shown.dataset.newcomer}` });
  }

  function drawMessage() {
    const message = field.value.replaceAll('{user}', NEWCOMER).replaceAll('{server}', () => shown.dataset.server);
    writeAsDiscord(shown, message);
    const texts = [];
    const walker = document.createTreeWalker(shown, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) texts.push(walker.currentNode);
    for (const text of texts.filter(({ data }) => data.includes(NEWCOMER))) {
      text.replaceWith(...text.data.split(NEWCOMER).flatMap((part, at) => (at ? [mention(), part] : [part])));
    }
    // Still there to be pressed: it then says what is missing.
    main.setAttribute('aria-disabled', String(isEmpty()));
    main.title = isEmpty() ? whyEmpty : '';
  }

  field.addEventListener('input', drawMessage);

  return {
    redraw: drawMessage,
    actions: {
      tones({ dataset: { message } }) {
        field.value = message;
        drawMessage();
      },
      continues() {
        if (isEmpty()) {
          notices.info(whyEmpty);
          return;
        }
        const message = field.value;
        saveInBackground('greeting', () => saveGreeting(message), setup.said.onb_greeting_save_failed);
        celebrateStep();
        wizard.next();
      },
    },
  };
});
