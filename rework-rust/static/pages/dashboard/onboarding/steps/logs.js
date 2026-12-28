// What is kept of the messages, and where it is published: the preview is what the
// channel will get.
import { channelPicker } from 'kotbo/onboarding-channel-picker';
import { drawPreview } from 'kotbo/onboarding-live-preview';
import { celebrateStep } from 'kotbo/onboarding-rewards';
import { saveInBackground } from 'kotbo/onboarding-saves';
import { filled, onScreen } from 'kotbo/onboarding-screens';
import { sendFilled } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';

const DELETED_COLOR = '#f23f43';
const USUAL_CHANNEL = 'logs';
const USUAL_RETENTION = 'standard';

onScreen('logs', (root) => {
  const said = JSON.parse(root.querySelector('.logs').dataset.said);
  const picker = channelPicker(root, 'logChannelId');
  const cards = [...root.querySelectorAll('[data-picks]')];

  /** Kept by an older setup, it may not be one of them. */
  const retention = () => {
    const { retention: kept } = wizard.answers;
    return cards.some(({ dataset }) => dataset.picks === kept) ? kept : USUAL_RETENTION;
  };

  return {
    redraw() {
      picker.redraw();
      const picked = retention();
      for (const card of cards) card.setAttribute('aria-pressed', String(card.dataset.picks === picked));
      const { days } = cards.find(({ dataset }) => dataset.picks === picked).closest('[data-days]').dataset;
      drawPreview(root, {
        channel: picker.channel || USUAL_CHANNEL,
        color: DELETED_COLOR,
        fields: [
          { name: `👤 ${said.onb_logs_preview_author}`, value: said.obx_lg_author },
          { name: `#️⃣ ${said.onb_logs_preview_channel}`, value: said.obx_lg_channel },
          { name: `💬 ${said.onb_logs_preview_content}`, value: said.obx_lg_content },
        ],
        note: filled(said.onb_logs_retention_note, { days }),
      });
    },
    actions: {
      picks: ({ dataset: { picks } }) => wizard.answer({ retention: picks }),
      continues() {
        const answers = { retention: retention(), logChannelId: picker.value };
        wizard.answer(answers);
        saveInBackground('logs', () => sendFilled('onboarding-logs', answers), said.onb_logs_save_failed);
        celebrateStep();
        wizard.next();
      },
    },
  };
});
