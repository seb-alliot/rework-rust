// `pages/dashboard/configuration/bot_identity.html`, as `CustomBot.svelte`: the
// preview that follows the profile, the start that waits for the bot to say how
// it went, the token tried on Discord before it is kept, the switches, the
// domain checked, and the bot looked for again when the tab comes back.
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const page = document.querySelector('[data-identity]');
const api = page?.dataset.api;
const fill = (text, values) => text.replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');
const reasonOf = (error) => error?.explained || error?.reason || document.body.dataset.saveFailed || '';
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** What the bot says of this server, read again without the page. */
async function status() {
  const response = await fetch(`${api}/custom-bot`, { headers: { Accept: 'application/json' } });
  if (!response.ok) throw new Error(String(response.status));
  return response.json();
}

const told = (errors, partial) => (errors?.length ? fill(partial, { details: errors.join(' · ') }) : '');

// ── Starting ────────────────────────────────────────────────────────────────

// The bot takes a few seconds to connect, and writes its error only then: the
// page reads it again until it runs or says why it doesn't.
async function start(button) {
  for (const each of document.querySelectorAll('[data-starts]')) each.disabled = true;
  try {
    await send('POST', `${api}/custom-bot/start`);
    notices.success(page.dataset.starting);
    for (const wait of [3000, 5000, 8000]) {
      await sleep(wait);
      const config = (await status().catch(() => null))?.config;
      if (config?.lastError || config?.isRunning) break;
    }
    location.reload();
  } catch (error) {
    notices.error(reasonOf(error));
    for (const each of document.querySelectorAll('[data-starts]')) each.disabled = false;
    button?.focus();
  }
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-starts]');
  if (button && !button.disabled) void start(button);
});

// ── The profile and its preview ─────────────────────────────────────────────

const form = document.getElementById('cb-profile');
if (form) {
  const preview = form.querySelector('.cb-preview');
  const shown = (name) => preview.querySelector(`[data-shows="${name}"]`);
  const field = (name) => form.elements[name];
  const activityLabels = Object.fromEntries([...(field('activityType')?.options ?? [])].map(({ value, text }) => [value, text]));
  const ownOn = preview.dataset.ownOn === 'true';

  const show = () => {
    shown('name').textContent = field('botName').value || preview.dataset.fallbackName;
    for (const [name, source] of [['avatar', 'botAvatarUrl'], ['banner', 'botBannerUrl']]) {
      const value = field(source).value;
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

  form.addEventListener('kotbo:written', ({ detail }) => {
    const partial = told(detail.answer?.profileErrors, form.dataset.partial);
    if (partial) notices.error(partial);
    else notices.success(form.dataset.savedText);
  });
}

// ── The server's own bot ────────────────────────────────────────────────────

const own = document.querySelector('[data-toggles-own]');
own?.addEventListener('change', async () => {
  const next = own.checked;
  if (!next && own.dataset.confirm && !await asks(own.dataset.confirm, { confirmLabel: own.dataset.confirmsLabel, tone: 'warning' })) {
    own.checked = true;
    return;
  }
  own.disabled = true;
  try {
    const answer = await send('PATCH', `${api}/custom-bot`, { enabled: next });
    const partial = told(answer?.profileErrors, own.dataset.partial);
    if (partial) notices.error(partial);
    location.reload();
  } catch (error) {
    notices.error(reasonOf(error));
    own.checked = !next;
    own.disabled = false;
  }
});

const domainOnly = document.querySelector('[data-toggles-domain-only]');
domainOnly?.addEventListener('change', async () => {
  domainOnly.disabled = true;
  try {
    await send('PATCH', `${api}/custom-bot`, { customDomainOnly: domainOnly.checked });
    notices.success(domainOnly.dataset.savedText);
    location.reload();
  } catch (error) {
    notices.error(reasonOf(error));
    domainOnly.checked = !domainOnly.checked;
    domainOnly.disabled = false;
  }
});

// The token: tried on Discord, then kept; the application's id is its bot's.
const connect = document.querySelector('[data-connects]');
if (connect) {
  const token = connect.elements.botToken;
  const submit = connect.querySelector('[type="submit"]');
  const eye = connect.querySelector('[data-shows-token]');
  const entry = document.querySelector('[data-token-entry]');
  const set = document.querySelector('[data-token-set]');
  token.addEventListener('input', () => { submit.disabled = !token.value.trim(); });
  eye.addEventListener('click', () => {
    const isShown = token.type === 'password';
    token.type = isShown ? 'text' : 'password';
    eye.setAttribute('aria-label', isShown ? eye.dataset.hide : eye.dataset.show);
    eye.querySelector('use')?.setAttribute('href', eye.querySelector('use').getAttribute('href').replace(/#.*$/, isShown ? '#eye-off' : '#eye'));
  });
  document.querySelector('[data-replaces-token]')?.addEventListener('click', () => {
    set.hidden = true;
    entry.hidden = false;
    token.focus();
  });
  connect.querySelector('[data-cancels-token]')?.addEventListener('click', () => {
    token.value = '';
    submit.disabled = true;
    entry.hidden = true;
    set.hidden = false;
  });
  connect.addEventListener('submit', async (event) => {
    event.preventDefault();
    const value = token.value.trim();
    if (!value) return;
    submit.disabled = true;
    try {
      const result = await send('POST', `${api}/custom-bot/validate`, { botToken: value });
      if (!result?.valid) {
        notices.error(result?.error || connect.dataset.invalid);
        submit.disabled = false;
        return;
      }
      const answer = await send('PATCH', `${api}/custom-bot`, {
        botToken: value,
        ...('hasClient' in connect.dataset ? {} : { botClientId: result.bot.id }),
      });
      notices.success(fill(connect.dataset.valid, { name: result.bot.username, id: result.bot.id }));
      if (answer?.config?.isRunning) await start();
      else location.reload();
    } catch (error) {
      notices.error(reasonOf(error));
      submit.disabled = false;
    }
  });
}

document.querySelector('[data-checks-invite]')?.addEventListener('click', async ({ currentTarget: button }) => {
  button.disabled = true;
  try {
    const answer = await status();
    if (!answer?.ownBot?.botInGuild) notices.error(button.dataset.notYet);
    else location.reload();
  } catch (error) {
    notices.error(reasonOf(error));
  }
  button.disabled = false;
});

// Back from Discord's invitation tab: is the bot there now?
if (page?.dataset.ownOn === 'true' && page.dataset.switched !== 'true') {
  addEventListener('focus', async () => {
    const answer = await status().catch(() => null);
    const isThere = answer?.ownBot?.botInGuild;
    const isRunning = answer?.config?.isRunning;
    if (isThere === undefined) return;
    if (String(isThere) !== page.dataset.inGuild || String(Boolean(isRunning)) !== page.dataset.running) location.reload();
  });
}

// The server is now served by its own bot: this dashboard no longer sees it.
document.querySelector('[data-switches]')?.addEventListener('kotbo:written', (event) => {
  event.preventDefault();
  const { dashboardUrl } = event.detail.answer ?? {};
  const { guild } = event.currentTarget.dataset;
  setTimeout(() => {
    if (dashboardUrl) location.href = `${dashboardUrl}/?guild=${guild}`;
    else location.reload();
  }, 1500);
});

// ── The domain ──────────────────────────────────────────────────────────────

const domain = document.querySelector('.cb-domain');
const host = domain?.querySelector('[data-host-field]');
if (host) {
  const showHost = () => {
    const saved = domain.dataset.host;
    const isChanged = host.value.trim().toLowerCase() !== saved;
    for (const part of document.querySelectorAll('[data-when-host]')) {
      part.hidden = part.dataset.whenHost === 'saved' ? !saved || isChanged : Boolean(saved) && !isChanged;
    }
    // The hint that the host changed is only said when there was one.
    const hint = domain.querySelector('.field__hint[data-when-host="changed"]');
    if (hint) hint.hidden = !saved || !isChanged;
  };
  host.addEventListener('input', showHost);
  showHost();
}

document.querySelector('[data-verifies-domain]')?.addEventListener('click', async ({ currentTarget: button }) => {
  button.disabled = true;
  try {
    const result = await send('POST', `${api}/custom-bot/domain/verify`);
    for (const [name, isOk] of Object.entries(result?.checks ?? {})) {
      const cell = document.querySelector(`[data-check="${name}"]`);
      if (!cell) continue;
      cell.textContent = isOk ? button.dataset.ok : button.dataset.missing;
      cell.className = `cb-dns__check ${isOk ? 'cb-ok' : 'cb-missing'}`;
    }
    if (result?.verified) {
      notices.success(button.dataset.verified);
      location.reload();
    } else notices.error(button.dataset.notReady);
  } catch (error) {
    notices.error(reasonOf(error));
  }
  button.disabled = false;
});

document.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-copies]');
  if (!button) return;
  try {
    await navigator.clipboard.writeText(button.dataset.copies);
    button.title = page.dataset.copied;
    button.classList.add('cb-copied');
    setTimeout(() => button.classList.remove('cb-copied'), 1500);
  } catch (error) {
    notices.error(reasonOf(error));
  }
});
