// `/verify/{guild_id}/{token}` (`pages/verification.html`): reads the
// verification session, sends the newcomer to Discord or checks a captcha,
// and tells the answer that comes back in the address.
import { send } from 'kotbo/send';
import { filled } from 'kotbo/public-look';

const root = document.querySelector('.verify');
const said = JSON.parse(root.dataset.said);
const { guild, token } = root.dataset;
const part = (name, within = root) => within.querySelector(`[data-verify-${name}]`);
const session = `/api/verify/${encodeURIComponent(guild)}/${encodeURIComponent(token)}`;

const REFUSALS = {
  expired: said.vfy_err_expired,
  oauth_failed: said.vfy_err_oauth,
  oauth_config: said.vfy_err_oauth_config,
  user_fetch: said.vfy_err_user,
  invalid_state: said.vfy_err_state,
  missing_params: said.vfy_err_params,
};

function show(state) {
  for (const one of root.querySelectorAll('[data-verify-state]')) one.hidden = one.dataset.verifyState !== state;
  return root.querySelector(`[data-verify-state="${state}"]`);
}

function refuse(why) {
  show('error');
  part('error').textContent = why;
}

function tell(result) {
  const shown = show(result.duplicateDetected ? 'duplicate' : 'success');
  part('message', shown).textContent = result.message ?? '';
  if (result.duplicateDetected) {
    part('linked').hidden = !result.duplicateUserId;
    part('linked').querySelector('code').textContent = result.duplicateUserId ?? '';
  } else if (result.inviteUrl && /^https:\/\//.test(result.inviteUrl)) {
    part('invite').href = result.inviteUrl;
    part('invite').hidden = false;
  }
}

/** What the detection of double accounts reads of the device. */
function deviceInfo() {
  try {
    return {
      userAgent: navigator.userAgent,
      platform: navigator.platform || navigator.userAgentData?.platform || 'inconnu',
      language: navigator.language,
      screenResolution: `${window.screen.width}x${window.screen.height}`,
      timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone || 'inconnu',
      deviceMemory: navigator.deviceMemory || null,
      hardwareConcurrency: navigator.hardwareConcurrency || null,
    };
  } catch {
    return {};
  }
}

function timeLeft(expiresAt) {
  if (!expiresAt) return '';
  const left = new Date(expiresAt).getTime() - Date.now();
  if (left <= 0) return said.vfy_expired;
  return filled(said.vfy_time_left, { hours: Math.floor(left / 3_600_000), minutes: Math.floor((left % 3_600_000) / 60_000) });
}

/** The captcha of a server that asks no Discord sign-in: the link names the newcomer. */
function withCaptcha(siteKey) {
  const confirms = part('confirms');
  const refusal = part('captcha-error');
  let captcha = null;
  let widget = null;
  const held = (value) => {
    captcha = value;
    confirms.disabled = !value;
  };
  const draw = () => {
    if (!window.turnstile || widget !== null) return;
    widget = window.turnstile.render(part('captcha'), {
      sitekey: siteKey, action: 'verify', callback: held, 'expired-callback': () => held(null), 'error-callback': () => held(null),
    });
  };
  if (siteKey) {
    const script = document.createElement('script');
    script.src = 'https://challenges.cloudflare.com/turnstile/v0/api.js';
    script.async = true;
    script.addEventListener('load', draw);
    document.head.append(script);
  }
  confirms.addEventListener('click', async () => {
    if (!captcha) return;
    confirms.disabled = true;
    confirms.setAttribute('aria-busy', 'true');
    confirms.querySelector('.verify__spinner').hidden = false;
    confirms.querySelector('.icon').hidden = true;
    try {
      tell(await send('POST', `${session}/captcha`, { cfToken: captcha, clientInfo: deviceInfo() }));
    } catch (error) {
      refusal.textContent = error instanceof TypeError ? said.vfy_err_network : error.reason || said.vfy_err_generic;
      refusal.hidden = false;
      // A token is taken once: a new widget.
      held(null);
      if (widget !== null) window.turnstile?.reset(widget);
    } finally {
      confirms.removeAttribute('aria-busy');
      confirms.querySelector('.verify__spinner').hidden = true;
      confirms.querySelector('.icon').hidden = false;
    }
  });
}

function withDiscord() {
  const starts = part('starts');
  starts.addEventListener('click', () => {
    starts.disabled = true;
    starts.setAttribute('aria-busy', 'true');
    starts.querySelector('span').textContent = starts.dataset.redirecting;
    const address = new URL(`${session}/oauth`, window.location.origin);
    try {
      // UTF-8, in the base 64 of addresses.
      const bytes = new TextEncoder().encode(JSON.stringify(deviceInfo()));
      const encoded = btoa(String.fromCharCode(...bytes)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
      address.searchParams.set('clientInfo', encoded);
    } catch {
      // Without it, the verification goes on.
    }
    window.location.href = address.toString();
  });
}

function open(info) {
  show('session');
  part('title').textContent = info.title ?? '';
  part('server').textContent = info.guildName ?? '';
  part('initial').textContent = (info.guildName ?? '').charAt(0);
  if (info.guildIcon) {
    part('icon').src = info.guildIcon;
    part('icon').hidden = false;
    part('initial').hidden = true;
  }
  part('expires').textContent = filled(said.vfy_expires_in, { time: timeLeft(info.expiresAt) });
  const isByLink = info.level === 'LINK';
  root.querySelector('[data-verify-by="captcha"]').hidden = !isByLink;
  root.querySelector('[data-verify-by="discord"]').hidden = isByLink;
  if (isByLink) withCaptcha(info.turnstileSiteKey);
  else withDiscord();
}

async function load() {
  const asked = new URLSearchParams(window.location.search);
  if (asked.get('error')) return refuse(REFUSALS[asked.get('error')] ?? said.vfy_err_generic);
  const result = asked.get('result');
  if (result) {
    try {
      const bytes = Uint8Array.from(atob(result.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0));
      return tell(JSON.parse(new TextDecoder().decode(bytes)));
    } catch {
      return refuse(said.vfy_err_result);
    }
  }
  if (!guild || !token) return refuse(said.vfy_err_link);
  try {
    const response = await fetch(session, { headers: { Accept: 'application/json' } });
    const answer = await response.json().catch(() => ({}));
    if (response.ok) return open(answer);
    return refuse(answer.error || said.vfy_err_session);
  } catch {
    return refuse(said.vfy_err_network);
  }
}

// The name and the logo of a white-label bot.
fetch('/api/branding').then((response) => response.json()).then((brand) => {
  if (brand?.name) part('brand').textContent = brand.name;
  if (brand?.logoUrl && /^https:\/\//.test(brand.logoUrl)) part('brand-logo').src = brand.logoUrl;
}).catch(() => {});

load();
