// The billing page: `templates/pages/dashboard/configuration/billing.html`.
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const page = document.querySelector('[data-billing]');
const said = page.dataset;
const code = page.querySelector('[data-referral-code]');

/** Runs one request from a button, which shows "Opening…" meanwhile. */
async function during(button, work, failure) {
  const label = [...button.querySelectorAll('span')].find((part) => part.offsetParent) ?? button;
  const before = label.textContent;
  const buttons = [...page.querySelectorAll('button')].filter((other) => !other.disabled);
  for (const other of buttons) other.disabled = true;
  label.textContent = said.opening;
  try {
    await work();
  } catch (problem) {
    notices.error(problem.explained ?? problem.reason ?? failure);
    label.textContent = before;
    for (const other of buttons) other.disabled = false;
  }
}

/** Leaves for the address the server answered, or fails. */
function leaveFor(answer) {
  if (!answer?.url) throw new Error('no address');
  location.href = answer.url;
}

page.addEventListener('click', async (event) => {
  const interval = event.target.closest('[data-picks-interval]');
  if (interval) {
    page.dataset.interval = interval.dataset.picksInterval;
    for (const choice of page.querySelectorAll('[data-picks-interval]')) {
      const isOn = choice === interval;
      choice.classList.toggle('is-on', isOn);
      choice.setAttribute('aria-pressed', String(isOn));
    }
    return;
  }

  const buys = event.target.closest('[data-buys]');
  if (buys) {
    const referralCode = code?.value.trim().toUpperCase();
    const asked = { plan: buys.dataset.buys, interval: page.dataset.interval };
    if (referralCode) asked.referralCode = referralCode;
    during(buys, async () => leaveFor(await send('POST', `${said.api}/billing/checkout`, asked)), said.noCheckout);
    return;
  }

  const portal = event.target.closest('[data-opens-portal]');
  if (portal) {
    during(portal, async () => leaveFor(await send('POST', `${said.api}/billing/portal`)), said.noPortal);
    return;
  }

  const owned = event.target.closest('[data-opens-portal-of]');
  if (owned) {
    const address = `/api/dashboard/billing/owned/${encodeURIComponent(owned.dataset.opensPortalOf)}/portal`;
    during(owned, async () => leaveFor(await send('POST', address)), said.noPortal);
    return;
  }

  const shows = event.target.closest('[data-shows-transfer]');
  if (shows) {
    const form = page.querySelector('#bl-transfer-form');
    form.hidden = !form.hidden;
    shows.setAttribute('aria-expanded', String(!form.hidden));
    return;
  }

  const transfers = event.target.closest('[data-transfers]');
  if (transfers) {
    const picked = page.querySelector('[data-transfer-target]').selectedOptions[0];
    if (!picked?.value) return;
    const question = said.transferQuestion.replace('{server}', picked.textContent);
    if (!await asks(question, { confirmLabel: said.transferLabel, tone: 'warning' })) return;
    during(transfers, async () => {
      await send('POST', `${said.api}/billing/transfer`, { targetGuildId: picked.value });
      notices.success(said.transferDone);
      location.href = picked.dataset.href;
    }, said.transferFailed);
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
  page.querySelector('[data-transfers]').disabled = !event.target.value;
});

code?.addEventListener('input', () => {
  page.classList.toggle('has-code', code.value.trim() !== '');
});

// Back from the payment page. Stripe tells the bot a moment after the member
// is back, so the page is read once more before the address is cleaned.
const address = new URL(location.href);
if (said.checkout === 'success' && !address.searchParams.has('fresh')) {
  setTimeout(() => {
    address.searchParams.set('fresh', '1');
    location.replace(address);
  }, 2500);
} else if (said.checkout) {
  address.searchParams.delete('checkout');
  address.searchParams.delete('fresh');
  history.replaceState(null, '', address);
  if (said.checkout === 'cancelled') notices.info(said.cancelled);
}
