// `/admin/activation` (`pages/administration/activation.html`): works out the
// length of the code to make, in minutes, and copies those of the list.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';

const MINUTES = { minute: 1, hour: 60, day: 1440 };
const { lang } = document.documentElement;
onPage('#code-form', (form, signal) => {
  const { accessType, durationMinutes, label } = form.elements;
  const amount = document.getElementById('code-amount');
  const unit = document.getElementById('code-unit');
  const limited = document.getElementById('code-length');

  const counted = (count, name) => new Intl.NumberFormat(lang, { style: 'unit', unit: name, unitDisplay: 'long' }).format(count);

  /** `15 jours`, `2 heures 30 minutes`: the two largest units, as the list has it. */
  function written(minutes) {
    const [days, hours, rest] = [Math.floor(minutes / MINUTES.day), Math.floor((minutes % MINUTES.day) / MINUTES.hour), minutes % MINUTES.hour];
    if (!days && !hours) return counted(Math.max(1, minutes), 'minute');
    const parts = days ? [[days, 'day'], [hours, 'hour']] : [[hours, 'hour'], [rest, 'minute']];
    return parts.filter(([count]) => count > 0).map((part) => counted(...part)).join(' ');
  }

  function draw() {
    const isPermanent = accessType.value === 'PERMANENT';
    const minutes = Math.round(amount.value * MINUTES[unit.value]);
    // Empty, the length is asked for again.
    durationMinutes.value = minutes >= 1 ? minutes : '';
    limited.disabled = isPermanent;
    limited.hidden = isPermanent;
    for (const about of form.querySelectorAll('[data-about]')) {
      about.hidden = (about.dataset.about === 'PERMANENT') !== isPermanent;
      if (about.dataset.said) about.textContent = about.dataset.said.replace('{duration}', written(minutes));
    }
    for (const group of form.querySelectorAll('[data-usual-in]')) {
      group.hidden = group.dataset.usualIn !== unit.value;
      for (const button of group.children) {
        const isPicked = button.value === amount.value;
        button.classList.toggle('btn-primary', isPicked);
        button.classList.toggle('btn-secondary', !isPicked);
        button.setAttribute('aria-pressed', String(isPicked));
      }
    }
  }

  form.addEventListener('input', draw);
  form.addEventListener('click', ({ target }) => {
    const usual = target.closest('[data-usual-in] button');
    if (!usual) return;
    amount.value = usual.value;
    draw();
  });
  form.addEventListener('htmx:beforeSwap', ({ detail }) => {
    if (!detail.isError) label.value = '';
  });

  document.addEventListener('click', ({ target }) => {
    const copies = target.closest('[data-copies-code]');
    if (!copies) return;
    // Refused, the code can still be selected.
    navigator.clipboard.writeText(copies.dataset.copiesCode).then(() => notices.success(form.querySelector('[data-copied]').dataset.copied), () => null);
  }, { signal });

  draw();
});
