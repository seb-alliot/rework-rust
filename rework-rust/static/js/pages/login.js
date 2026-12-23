// The way in: `pages/login.html`. The sign-in is a full page trip to Discord;
// `/api/config` says first whether it can work.
const RETURN_KEY = 'kotbo-login-return-to';

const page = document.querySelector('.login');
const said = JSON.parse(page.dataset.said);
const go = document.querySelector('[data-login-go]');
const retry = document.querySelector('[data-login-retry]');

const isInternal = (path) => typeof path === 'string' && path.startsWith('/') && !path.startsWith('//');

/**
 * The page asked before the sign-in: the one in the address, else the one the
 * dashboard kept. Forgotten once read: it is only worth this trip.
 */
function returnPath() {
  const asked = new URLSearchParams(location.search).get('returnTo');
  let kept = null;
  try {
    kept = sessionStorage.getItem(RETURN_KEY);
    sessionStorage.removeItem(RETURN_KEY);
  } catch {
    // Storage refused: the sign-in leads to the first page.
  }
  return [asked, kept].find(isInternal) ?? null;
}

const back = returnPath();

// Nobody is signed in here: the servers and pages of the last account aren't
// for the next one.
for (const key of ['kotbo_guild_id', 'sidebar_favorites', 'nav_recents']) localStorage.removeItem(key);

function tell(reason) {
  document.querySelector('[data-login-reason]').textContent = reason ?? '';
  document.querySelector('[data-login-error]').hidden = !reason;
}

/** Why Discord can't sign anyone in, or `null`. */
async function refusal() {
  try {
    const response = await fetch('/api/config', { headers: { Accept: 'application/json' } });
    if (!(response.headers.get('content-type') ?? '').includes('application/json')) return said.login_api_config_invalid;
    const answer = await response.json();
    if (response.ok) return null;
    if (answer?.missing?.length) return said.login_oauth_invalid.replace('{missing}', answer.missing.join(', '));
    return answer?.error || said.login_unexpected_error;
  } catch {
    return said.login_api_unreachable;
  }
}

function setLeaving(isLeaving) {
  go.disabled = isLeaving;
  go.setAttribute('aria-busy', String(isLeaving));
}

go.addEventListener('click', async () => {
  setLeaving(true);
  tell(null);
  const reason = await refusal();
  if (reason) {
    setLeaving(false);
    tell(reason);
    return;
  }
  location.assign(`/api/auth/discord/login${back ? `?returnTo=${encodeURIComponent(back)}` : ''}`);
});

retry.addEventListener('click', async () => {
  retry.disabled = true;
  tell(await refusal());
  retry.disabled = false;
});

// Back from Discord with the browser's button: the page restored isn't leaving.
addEventListener('pageshow', () => setLeaving(false));

const failure = new URLSearchParams(location.search).get('error');
if (failure) {
  tell({ auth_failed: said.login_auth_failed, no_code: said.login_no_code }[failure] ?? said.login_unexpected_error);
  history.replaceState({}, '', location.pathname);
} else {
  tell(await refusal());
}

const branding = await fetch('/api/branding').then((response) => response.json()).catch(() => null);
if (branding?.name) for (const name of document.querySelectorAll('[data-brand-name]')) name.textContent = branding.name;
if (branding?.logoUrl) for (const logo of document.querySelectorAll('[data-brand-logo]')) logo.src = branding.logoUrl;
