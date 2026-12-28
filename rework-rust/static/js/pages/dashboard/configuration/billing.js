// The billing page: `templates/pages/dashboard/configuration/billing.html`.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { openPage } from 'kotbo/show';

onPage('[data-billing]', (page, signal) => {
  const said = page.dataset;
  const code = page.querySelector('[data-referral-code]');

  // The button that opens another page says so meanwhile, and until the page is left.
  let opening;
  page.addEventListener('htmx:beforeRequest', ({ detail }) => {
    const button = detail.requestConfig.triggeringEvent?.submitter;
    if (!button) return;
    const label = [...button.querySelectorAll('span')].find((part) => part.offsetParent) ?? button;
    opening = { label, before: label.textContent };
    label.textContent = said.opening;
  });
  for (const type of ['htmx:responseError', 'htmx:sendError']) {
    page.addEventListener(type, () => {
      if (opening) opening.label.textContent = opening.before;
    });
  }

  page.addEventListener('click', (event) => {
    const interval = event.target.closest('[data-picks-interval]');
    if (interval) {
      page.dataset.interval = interval.dataset.picksInterval;
      page.querySelector('[name="interval"]').value = interval.dataset.picksInterval;
      for (const choice of page.querySelectorAll('[data-picks-interval]')) {
        const isOn = choice === interval;
        choice.classList.toggle('is-on', isOn);
        choice.setAttribute('aria-pressed', String(isOn));
      }
      return;
    }

    const shows = event.target.closest('[data-shows-transfer]');
    if (shows) {
      const form = page.querySelector('#bl-transfer-form');
      form.hidden = !form.hidden;
      shows.setAttribute('aria-expanded', String(!form.hidden));
      return;
    }

    const copies = event.target.closest('[data-copies-code]');
    if (copies) {
      navigator.clipboard?.writeText(copies.dataset.copiesCode).then(() => {
        const label = copies.querySelector('span');
        const before = label.textContent;
        label.textContent = said.copied;
        setTimeout(() => { label.textContent = before; }, 2000);
      }, () => {});
    }
  });

  page.querySelector('[data-transfer-target]')?.addEventListener('change', (event) => {
    const button = page.querySelector('[data-transfers]');
    button.disabled = !event.target.value;
    button.dataset.confirms = said.transferQuestion.replace('{server}', event.target.selectedOptions[0].textContent);
  });

  code?.addEventListener('input', () => {
    page.classList.toggle('has-code', code.value.trim() !== '');
  });

  // Back from the payment page. Stripe tells the bot a moment after the member
  // is back, so the page is read once more before the address is cleaned.
  const address = new URL(location.href);
  if (said.checkout === 'success' && !address.searchParams.has('fresh')) {
    const timer = setTimeout(() => {
      address.searchParams.set('fresh', '1');
      openPage(address, { replaces: true });
    }, 2500);
    signal.addEventListener('abort', () => clearTimeout(timer), { once: true });
  } else if (said.checkout) {
    address.searchParams.delete('checkout');
    address.searchParams.delete('fresh');
    history.replaceState(history.state, '', address);
    if (said.checkout === 'cancelled') notices.info(said.cancelled);
  }
});
