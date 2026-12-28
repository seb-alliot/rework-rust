// `components/archipelago/purse.html`: the balance of the member picked is asked for, and
// nothing is given or taken before it is known.
import { onPage } from 'kotbo/page';

function start(form) {
  const { member, amount } = form.elements;
  const [give, take] = ['give', 'take'].map((way) => form.querySelector(`button[value="${way}"]`));
  const asking = form.querySelector('[data-asks-balance]');
  const balance = () => form.querySelector('[data-balance]');
  let asked = member.value;

  function sync() {
    const isReady = 'isKnown' in balance().dataset && amount.value !== '' && amount.validity.valid;
    give.disabled = !isReady;
    take.disabled = !isReady || 'isEmpty' in balance().dataset;
  }

  form.addEventListener('input', sync);
  form.addEventListener('change', () => {
    if (member.value === asked) return;
    asked = member.value;
    balance().textContent = '';
    delete balance().dataset.isKnown;
    sync();
    if (asked) asking.dispatchEvent(new Event('archipelago:picked'));
  });
  // The balance of someone who is no longer the one picked.
  form.addEventListener('htmx:beforeSwap', (event) => {
    const sent = event.detail.requestConfig.parameters.member;
    if (sent !== asked) event.detail.shouldSwap = false;
  });
  form.addEventListener('kotbo:saved', () => { amount.value = ''; });
  form.addEventListener('htmx:afterRequest', sync);
  form.addEventListener('kotbo:replaced', sync);
}

onPage('[data-archipelago-purse]', () => document.querySelectorAll('[data-archipelago-purse]').forEach(start));
