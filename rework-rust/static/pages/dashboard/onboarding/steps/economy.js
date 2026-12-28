// The currency of the server, and how fast it is earned. The preview is the answer of
// the bot to a daily reward.
import { drawPreview, writeAsDiscord } from 'kotbo/onboarding-live-preview';
import { celebrateStep } from 'kotbo/onboarding-rewards';
import { attempt, filled, onScreen } from 'kotbo/onboarding-screens';
import { sendForm } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';
import { notices } from 'kotbo/notices';

const USUAL_COLOR = '#F59E0B';
const OF_SERVER = /^<a?:\w{2,32}:\d{15,25}>$/;
const DAYS_SAVED = 7;

onScreen('economy', (root) => {
  const box = root.querySelector('[data-economy]');
  const { rhythms, usualRhythm, usualName, unnamed, usualEmoji } = JSON.parse(box.dataset.economy);
  const said = JSON.parse(box.dataset.said);
  const form = root.querySelector('#onboarding-economy');
  const [typed, shown, picked, nameField] = ['[data-emoji]', '[data-server-emoji]', '[name="picked"]', '[data-name]'].map((selector) => root.querySelector(selector));

  const now = () => ({
    name: wizard.answers.currencyName ?? usualName,
    emoji: wizard.answers.currencyEmoji ?? usualEmoji,
    rhythm: wizard.answers.economyRhythm ?? usualRhythm,
  });

  // What is being typed isn't written again: the cursor would move.
  const write = (field, value) => {
    if (field.value !== value) field.value = value;
  };

  function redraw() {
    const { name, emoji, rhythm } = now();
    const isOfServer = OF_SERVER.test(emoji);
    typed.hidden = isOfServer;
    shown.hidden = !isOfServer;
    if (isOfServer) writeAsDiscord(shown, emoji);
    else write(typed, emoji);
    write(nameField, name);
    for (const card of root.querySelectorAll('[data-picks]')) card.setAttribute('aria-pressed', String(card.dataset.picks === rhythm));

    const { dailyRewardMin: min, dailyRewardMax: max, dailyCooldownHour: hours } = rhythms[rhythm] ?? rhythms[usualRhythm];
    // The middle: the first reward would belie the highest one.
    const sample = Math.round((min + max) / 2);
    const currency = name.trim() || unnamed;
    drawPreview(root, {
      color: wizard.answers.panelColor ?? USUAL_COLOR,
      text: filled(said.onb_economy_preview_daily_line, { amount: `${emoji} ${sample}`, currency, hours }),
      fields: [{
        name: `${emoji} ${said.onb_economy_preview_balance}`,
        value: `${(sample * DAYS_SAVED).toLocaleString(document.documentElement.lang)} ${currency}`,
      }],
      note: filled(said.onb_economy_preview_daily_range, { min, max, hours }),
    });
  }

  typed.addEventListener('input', () => wizard.answer({ currencyEmoji: typed.value }));
  nameField.addEventListener('input', () => wizard.answer({ currencyName: nameField.value }));
  // Emptied at once, so that the same one can be picked again.
  picked.addEventListener('change', () => {
    const emoji = picked.value;
    if (!emoji) return;
    picked.value = '';
    picked.parentElement.dispatchEvent(new Event('kotbo:filled', { bubbles: true }));
    wizard.answer({ currencyEmoji: emoji });
  });

  async function applies() {
    const { name, emoji, rhythm } = now();
    const currencyName = name.trim();
    if (!currencyName) {
      notices.error(said.onb_economy_currency_name_required);
      return;
    }
    await attempt(async () => {
      const values = { currencyName, currencyEmoji: emoji, ...(rhythms[rhythm] ?? rhythms[usualRhythm]) };
      for (const [field, value] of Object.entries(values)) form.elements[field].value = value;
      await sendForm(form);
      wizard.answer({ currencyName, currencyEmoji: emoji, economyRhythm: rhythm });
      celebrateStep();
      wizard.complete('economy');
    }, said.onb_economy_save_failed);
  }

  return {
    redraw,
    actions: {
      picks: ({ dataset: { picks } }) => wizard.answer({ economyRhythm: picks }),
      suggests: ({ dataset }) => wizard.answer({ currencyName: dataset.suggested, currencyEmoji: dataset.with }),
      'clears-emoji': () => wizard.answer({ currencyEmoji: usualEmoji }),
      applies,
    },
  };
});
