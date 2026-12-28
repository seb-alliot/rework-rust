// `pages/dashboard/configuration/_bot_identity_content.html`, as `CustomBot.svelte`:
// the preview that follows the profile, the token shown or typed again, and the
// parts that follow the domain being written. The page may be drawn again by htmx.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';

const fill = (text, values) => text.replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');

// ── The profile and its preview ─────────────────────────────────────────────

function dressProfile(form) {
  const preview = form.querySelector('.cb-preview');
  const shown = (name) => preview.querySelector(`[data-shows="${name}"]`);
  const field = (name) => form.elements[name];
  const activityLabels = Object.fromEntries([...(field('activityType')?.options ?? [])].map(({ value, text }) => [value, text]));
  const ownOn = preview.dataset.ownOn === 'true';

  const show = () => {
    shown('name').textContent = field('botName').value || preview.dataset.fallbackName;
    for (const [name, source] of [['avatar', 'botAvatarUrl'], ['banner', 'botBannerUrl']]) {
      const value = field(source).closest('[data-image-picker]').querySelector('img').getAttribute('src');
      shown(name).hidden = !value;
      if (value) shown(name).src = value;
      else shown(name).removeAttribute('src');
    }
    shown('no-avatar').hidden = Boolean(field('botAvatarUrl').value);
    const bio = field('botBio');
    shown('bio').textContent = bio.value;
    shown('bio').hidden = !bio.value;
    const count = document.getElementById('cb-bio-help');
    if (count) count.textContent = fill(bio.dataset.count, { count: bio.value.length });
    if (!ownOn) return;
    const picked = form.querySelector('[name="botStatus"]:checked');
    shown('status').className = `cb-dot cb-dot--${picked?.dataset.dot ?? 'online'} cb-card-preview__status`;
    const type = field('activityType').value;
    const text = field('activityText').value;
    const label = type !== 'NONE' && text ? `${activityLabels[type] ?? ''} ${text}` : '';
    shown('activity').textContent = label;
    shown('activity').hidden = !label;
    for (const part of form.querySelectorAll('[data-unless-activity]')) part.hidden = type === part.dataset.unlessActivity;
    for (const part of form.querySelectorAll('[data-if-activity]')) part.hidden = type !== part.dataset.ifActivity;
  };
  form.addEventListener('input', show);
  form.addEventListener('change', show);
  show();
}

// ── The token ───────────────────────────────────────────────────────────────

/** Its field, or the token already kept. */
function showEntry(isShown) {
  const token = document.querySelector('[data-connects] [name="token"]');
  document.querySelector('[data-token-entry]').hidden = !isShown;
  document.querySelector('[data-token-set]').hidden = isShown;
  token.value = '';
  token.dispatchEvent(new Event('input', { bubbles: true }));
  if (isShown) token.focus();
}

function showSubmit() {
  const form = document.querySelector('[data-connects]');
  if (!form) return;
  const submit = form.querySelector('[type="submit"]');
  submit.disabled = !form.elements.token.value.trim();
  submit.title = submit.disabled ? submit.dataset.needsToken : '';
}

document.addEventListener('click', ({ target }) => {
  if (target.closest('[data-replaces-token]')) showEntry(true);
  if (target.closest('[data-cancels-token]')) showEntry(false);
  const eye = target.closest('[data-connects] [data-shows-token]');
  if (!eye) return;
  const { token } = eye.form.elements;
  const isShown = token.type === 'password';
  token.type = isShown ? 'text' : 'password';
  eye.setAttribute('aria-label', isShown ? eye.dataset.hide : eye.dataset.show);
  eye.querySelector('use')?.setAttribute('href', eye.querySelector('use').getAttribute('href').replace(/#.*$/, isShown ? '#eye-off' : '#eye'));
});

// ── The domain ──────────────────────────────────────────────────────────────

function showHost() {
  const domain = document.querySelector('.cb-domain');
  const host = domain?.querySelector('[data-host-field]');
  if (!host) return;
  const saved = domain.dataset.host;
  const isChanged = host.value.trim().toLowerCase() !== saved;
  for (const part of document.querySelectorAll('[data-when-host]')) {
    part.hidden = part.dataset.whenHost === 'saved' ? !saved || isChanged : Boolean(saved) && !isChanged;
  }
  // The hint that the host changed is only said when there was one.
  const hint = domain.querySelector('.field__hint[data-when-host="changed"]');
  if (hint) hint.hidden = !saved || !isChanged;
}

document.addEventListener('input', ({ target }) => {
  if (target.matches('[data-host-field]')) showHost();
  if (target.closest('[data-connects]')) showSubmit();
});

document.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-copies-value]');
  if (!button) return;
  try {
    await navigator.clipboard.writeText(button.dataset.copiesValue);
    button.title = button.dataset.copied;
    button.classList.add('cb-copied');
    setTimeout(() => button.classList.remove('cb-copied'), 1500);
  } catch {
    notices.error(document.body.dataset.saveFailed);
  }
});

// ── Drawn by the server, at first then by htmx ──────────────────────────────

function dress(part) {
  const form = part.querySelector('#cb-profile');
  if (form) dressProfile(form);
  showHost();
  showSubmit();
}
dress(document);
document.addEventListener('kotbo:added', ({ target }) => dress(target));

// Listened to here rather than by htmx, whose `from:window` outlives the page.
onPage('#custom-bot', (_, signal) => {
  addEventListener('focus', () => {
    const reads = document.querySelector('#custom-bot [data-when-back]');
    if (reads) window.htmx.trigger(reads, 'kotbo:back');
  }, { signal });
});
