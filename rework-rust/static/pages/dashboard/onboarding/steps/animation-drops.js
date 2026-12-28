// Where the drops fall, and how often. What is picked is sent while the next step opens.
import { notices } from 'kotbo/notices';
import { channelPicker } from 'kotbo/onboarding-channel-picker';
import { drawPreview } from 'kotbo/onboarding-live-preview';
import { celebrateStep } from 'kotbo/onboarding-rewards';
import { keepForm, saveInBackground } from 'kotbo/onboarding-saves';
import { filled, onScreen } from 'kotbo/onboarding-screens';
import { sendForm } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';

const USUAL_COLOR = '#10B981';
const MINUTES_PER_HOUR = 60;

/** « 4 h », « 1 h 30 min »: in the language of the page, without a text to translate. */
function duration(minutes) {
  const { lang } = document.documentElement;
  const written = (value, unit) => (value ? [new Intl.NumberFormat(lang, { style: 'unit', unit, unitDisplay: 'short' }).format(value)] : []);
  return [...written(Math.floor(minutes / MINUTES_PER_HOUR), 'hour'), ...written(minutes % MINUTES_PER_HOUR, 'minute')].join(' ');
}

onScreen('animation-drops', (root) => {
  const box = root.querySelector('[data-drops]');
  const { minutes, usualRhythm, usualChannel } = JSON.parse(box.dataset.drops);
  const said = JSON.parse(box.dataset.said);
  const picker = channelPicker(root, 'dropChannelId');

  const rhythm = () => (minutes[wizard.answers.dropRhythm] ? wizard.answers.dropRhythm : usualRhythm);

  function redraw() {
    picker.redraw();
    for (const card of root.querySelectorAll('[data-picks]')) card.setAttribute('aria-pressed', String(card.dataset.picks === rhythm()));
    drawPreview(root, {
      channel: picker.channel || usualChannel,
      color: wizard.answers.panelColor ?? USUAL_COLOR,
      text: said.onb_drops_preview_line,
      fields: [{ name: `⚡ ${said.obx_dr_reward}`, value: said.obx_dr_reward_value }],
      note: filled(said.onb_drops_interval_note, { every: duration(minutes[rhythm()]) }),
    });
  }

  function applies() {
    const channel = picker.value;
    if (!channel) {
      notices.error(said.onb_drops_channel_required);
      return;
    }
    const answers = { dropRhythm: rhythm(), dropChannelId: channel };
    const form = keepForm(root.querySelector('#onboarding-drops'));
    form.elements.channel.value = channel;
    form.elements.rhythm.value = answers.dropRhythm;
    wizard.answer(answers);
    saveInBackground('animation-drops', async () => {
      await sendForm(form);
      form.remove();
      notices.success(said.api_ok_update_drop_global_settings);
      notices.success(said.api_ok_update_drop_type_settings);
    }, said.onb_drops_save_failed);
    celebrateStep();
    wizard.next();
  }

  return {
    redraw,
    actions: {
      picks: ({ dataset: { picks } }) => wizard.answer({ dropRhythm: picks }),
      applies,
    },
  };
});
