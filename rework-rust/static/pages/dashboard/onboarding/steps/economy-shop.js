// What the currency buys. Each object has its form under its card, with its price; those
// that are picked are sent one after the other.
import { notices } from 'kotbo/notices';
import { drawPreview, writeAsDiscord } from 'kotbo/onboarding-live-preview';
import { celebrateStep } from 'kotbo/onboarding-rewards';
import { attempt, filled, onScreen } from 'kotbo/onboarding-screens';
import { sendForm } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';

const COLOR = '#f0b232';

onScreen('economy-shop', (root) => {
  const box = root.querySelector('[data-shop]');
  const { items, usualCurrency, usualEmoji } = JSON.parse(box.dataset.shop);
  const said = JSON.parse(box.dataset.said);

  const formOf = (key) => root.querySelector(`#shop-${key}`);
  const priceOf = (key) => Math.trunc(Number(formOf(key).elements.price.value)) || 0;
  const picked = () => wizard.answers.shopKeys ?? items.filter(({ isUsual }) => isUsual).map(({ key }) => key);
  const chosen = () => items.filter(({ key }) => picked().includes(key));

  function redraw() {
    const currency = wizard.answers.currencyName ?? usualCurrency;
    const emoji = wizard.answers.currencyEmoji ?? usualEmoji;
    const some = chosen();
    for (const { key } of items) {
      const isPicked = some.some((item) => item.key === key);
      root.querySelector(`[data-toggles="${key}"]`).setAttribute('aria-pressed', String(isPicked));
      const form = formOf(key);
      form.hidden = !isPicked;
      writeAsDiscord(form.querySelector('[data-emoji]'), emoji);
      form.querySelector('[data-currency]').textContent = currency;
    }
    root.querySelector('[data-count]').textContent = some.length
      ? filled(said.onb_economy_shop_selected, { count: some.length })
      : said.onb_economy_shop_empty;
    const { lang } = document.documentElement;
    drawPreview(root, {
      color: COLOR,
      text: some.length ? '' : said.onb_economy_shop_empty,
      fields: some.map(({ key, title, effect }) => ({
        name: title,
        value: `${effect} · ${priceOf(key).toLocaleString(lang)} ${emoji} ${currency}`,
      })),
    });
  }

  root.addEventListener('input', redraw);
  // Enter in a price would send its object alone.
  root.addEventListener('keydown', (event) => {
    if (event.key === 'Enter' && event.target.matches('[name="price"]')) event.preventDefault();
  });

  /** One at a time: each creation numbers the catalogue again. */
  async function sell(some) {
    for (const { key } of some) {
      const form = formOf(key);
      form.elements.price.value = priceOf(key);
      try {
        await sendForm(form);
      } catch (error) {
        // One of that name may be there already: the others don't wait for it.
        console.warn(error);
        notices.info(error.reason || said.onb_shop_items_kept);
      }
    }
  }

  return {
    redraw,
    actions: {
      toggles({ dataset: { toggles } }) {
        const keys = picked();
        wizard.answer({ shopKeys: keys.includes(toggles) ? keys.filter((key) => key !== toggles) : [...keys, toggles] });
      },
      applies: () => attempt(async () => {
        const some = chosen();
        if (some.length) {
          await sell(some);
          wizard.answer({ shopKeys: picked() });
          celebrateStep();
        }
        wizard.complete('economy-shop');
      }, said.onb_shop_items_kept),
    },
  };
});
