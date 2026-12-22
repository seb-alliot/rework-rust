// The appeals tab, as `BanAppeals.svelte` runs it: the public link, the decision
// on an appeal and on each sanction it contests, and what the settings form
// cannot say by itself (the cooldown and form of each kind of sanction).
import { send } from 'kotbo/send';

const failure = (reason, fallback) => (typeof reason === 'string' && reason ? reason : fallback);

// ── The public link ──
document.addEventListener('click', ({ target }) => {
  const copier = target.closest('[data-copies-path]');
  if (!copier) return;
  navigator.clipboard.writeText(`${location.origin}${copier.dataset.copiesPath}`).then(() => alert(copier.dataset.copied));
});

// ── One appeal ──
const box = document.querySelector('[data-appeal]');
if (box) {
  const words = box.dataset;
  const reasonField = box.querySelector('[data-decision-reason]');
  const reason = () => reasonField?.value.trim() ?? '';
  const closed = box.closest('article')?.querySelector('.ba-appeal__head')?.getAttribute('href');
  const outcomes = () => Object.fromEntries([...box.querySelectorAll('[data-outcome]')].map((select) => [select.dataset.outcome, select.value]));
  const buttons = () => [...box.querySelectorAll('button')];

  async function post(path, body, said, next) {
    for (const button of buttons()) button.disabled = true;
    try {
      await send('POST', `${words.api}${path}`, body);
      alert(said);
      if (next) location.assign(next);
      else location.reload();
    } catch ({ reason: why }) {
      alert(failure(why, words.failed));
      for (const button of buttons()) button.disabled = false;
    }
  }

  box.addEventListener('click', ({ target }) => {
    const applies = target.closest('[data-applies]');
    if (applies) {
      const item = applies.dataset.applies;
      const outcome = box.querySelector(`[data-outcome="${item}"]`)?.value ?? 'UPHELD';
      if (outcome === 'DELETED' && !confirm(words.deleteItem)) return;
      post(`/items/${item}`, { outcome, note: reason() || undefined }, words.applied);
      return;
    }
    const decides = target.closest('[data-decides]');
    if (decides) {
      const decision = decides.dataset.decides;
      if (decision !== 'ACCEPTED' && !reason()) return alert(words.reasonRequired);
      if (decision === 'DENIED_PERMANENT' && !confirm(words.permanent)) return;
      post('/decide', { decision, reason: reason() || undefined, outcomes: outcomes() }, decision === 'ACCEPTED' ? words.accepted : words.denied, closed);
      return;
    }
    if (target.closest('[data-asks-info]')) {
      if (!reason()) return alert(words.askQuestion);
      post('/request-info', { question: reason() }, words.infoSent, closed);
    }
  });
}

// ── The settings ──
const config = document.getElementById('ba-config');
if (config) {
  const url = `${location.origin}${config.dataset.public}`;
  for (const text of config.querySelectorAll('[data-with-url]')) text.textContent = text.dataset.withUrl.replaceAll('{url}', url);

  // The cooldown and form of a kind show only while that kind may be appealed.
  config.addEventListener('change', ({ target }) => {
    if (target.name === 'appealableTypes') {
      const more = target.closest('.ba-type')?.querySelector('[data-type-more]');
      if (more) more.hidden = !target.checked;
    }
  });
  const cooldown = config.querySelector('[name="cooldownDays"]');
  const label = config.querySelector('[data-cooldown-label]');
  cooldown?.addEventListener('input', () => {
    const days = Number(cooldown.value);
    label.textContent = (days > 1 ? label.dataset.other : label.dataset.one).replaceAll('{days}', days);
  });

  // As `setTypeCooldown` and `setTypeForm`: a kind left to the default is not kept.
  function byType(attribute, read) {
    const kept = {};
    for (const field of config.querySelectorAll(`[${attribute}]`)) {
      const value = read(field.value);
      if (value !== undefined) kept[field.getAttribute(attribute)] = value;
    }
    return Object.keys(kept).length ? kept : null;
  }
  const days = (raw) => {
    const parsed = Number(raw);
    return raw === '' || !Number.isFinite(parsed) || parsed < 0 ? undefined : Math.min(365, Math.round(parsed));
  };
  const completed = ({ detail }) => {
    for (const body of detail.bodies) {
      body.cooldownByType = byType('data-type-cooldown', days);
      body.formIdByType = byType('data-type-form', (raw) => raw || undefined);
    }
  };
  config.addEventListener('kotbo:write', completed);
  // The event does not bubble: the button that creates the default form sends the form too.
  for (const button of config.querySelectorAll('[data-sends-form]')) button.addEventListener('kotbo:write', completed);
}
