// The widget tab: turning the member's card on and off, pushing the cards to
// Discord again (the bot does it), and the token the widgets of a phone or a
// desktop read the statistics with.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const root = document.querySelector('[data-widget]');
const said = JSON.parse(root.dataset.said);
const api = root.dataset.api;
const isActive = 'active' in root.dataset;
const HIDDEN_TOKEN = '•'.repeat(32);
const COPIED_FOR = 1500;

let token = root.dataset.token;
let isTokenShown = false;

const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, name) => values[name] ?? whole);
const dataUrl = () => (token ? `${location.origin}/api/public/widget-data?token=${token}` : '');
const iosParameter = () => `${token}|${location.origin}`;

function showToken() {
  const shown = root.querySelector('[data-token-shown]');
  if (!shown) return;
  shown.textContent = isTokenShown ? token || '-' : HIDDEN_TOKEN;
  root.querySelector('[data-shows-token]').textContent = isTokenShown ? said.pwp_hide : said.pwp_show;
  root.querySelector('[data-ios-parameter]').textContent = iosParameter();
}

/** A card made before the tokens existed gets its own when it is read. */
async function readToken() {
  if (!isActive || token) return;
  try {
    const answer = await (await fetch(`${api}/widget`)).json();
    token = answer?.mySubscription?.token ?? '';
    showToken();
  } catch {
    // Shown as missing: renewing it gives one.
  }
}

async function copy(button) {
  const text = { token, ios: iosParameter(), url: dataUrl() }[button.dataset.copies];
  if (button.dataset.copies === 'token' && !token) return;
  try {
    await navigator.clipboard.writeText(text);
    button.textContent = said.pwp_copied;
    clearTimeout(button.copied);
    button.copied = setTimeout(() => { button.textContent = button.dataset.label; }, COPIED_FOR);
  } catch {
    notices.error(said.pwp_copy_failed);
  }
}

async function copyScript(button) {
  const label = button.querySelector('span');
  const usual = label.textContent;
  button.disabled = true;
  label.textContent = said.pwp_copying;
  try {
    const response = await fetch('/kotbo-widget-discord-v2.js', { cache: 'no-store' });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    await navigator.clipboard.writeText(await response.text());
    notices.success(said.pwp_script_copied);
  } catch {
    notices.error(said.pwp_script_copy_failed);
  }
  button.disabled = false;
  label.textContent = usual;
}

async function renewToken(button) {
  button.disabled = true;
  try {
    const answer = await send('POST', `${api}/widget/rotate-token`);
    if (answer?.token) {
      token = answer.token;
      showToken();
      notices.success(said.pwp_token_rotated);
    }
  } catch {
    notices.error(said.pwp_token_rotate_failed);
  }
  button.disabled = false;
}

/** What each button asks the bot, and what to say of its answer; `true` when the
 * page must be read again. */
const ACTIONS = {
  activate: {
    failed: said.pwp_activate_failed,
    done(answer) {
      if (answer?.pushResult?.ok === false) notices.warning(answer.pushResult.error || said.pwp_sync_failed);
      else notices.success(said.pwp_synced);
      return true;
    },
  },
  deactivate: {
    failed: said.pwp_disable_failed,
    done() {
      notices.success(said.pwp_disabled);
      return true;
    },
  },
  refresh: {
    failed: said.pulse_refresh_error,
    done(answer) {
      if (answer?.pushResult?.ok) notices.success(said.pwp_refreshed);
      return false;
    },
  },
  'refresh-all': {
    failed: said.pwp_refresh_all_failed,
    done(answer) {
      const failures = Array.isArray(answer?.failures) ? answer.failures : [];
      const counts = { success: answer?.success ?? 0, failed: answer?.failed ?? 0 };
      const details = failures.map(({ userId, error }) => `${userId}: ${error}`).join(' · ');
      if (failures.length) notices.warning(filled(said.pwp_refresh_all_partial, { ...counts, details }));
      else notices.success(filled(said.pwp_refresh_all_done, counts));
      return false;
    },
  },
};

async function act(name) {
  const buttons = root.querySelectorAll('[data-does]');
  for (const button of buttons) button.disabled = true;
  try {
    const answer = await send('POST', `${api}/widget/${name}`);
    if (ACTIONS[name].done(answer)) return location.reload();
  } catch {
    notices.error(ACTIONS[name].failed);
  }
  for (const button of buttons) button.disabled = false;
}

root.addEventListener('click', ({ target }) => {
  const button = target.closest('button');
  if (!button) return;
  if (button.dataset.does) act(button.dataset.does);
  else if (button.dataset.copies) copy(button);
  else if ('copiesScript' in button.dataset) copyScript(button);
  else if ('renewsToken' in button.dataset) renewToken(button);
  else if ('showsToken' in button.dataset) {
    isTokenShown = !isTokenShown;
    showToken();
  }
});

// The keys of a Mac, where the page says those of a PC.
if (/Mac|iPhone|iPad|iPod/.test(navigator.platform || navigator.userAgent || '')) {
  for (const keys of root.querySelectorAll('[data-on-apple]')) keys.textContent = keys.dataset.onApple;
}
showToken();
readToken();
