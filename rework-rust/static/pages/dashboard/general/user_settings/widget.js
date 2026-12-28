// The widget tab: the token the widgets of a phone or a desktop read the statistics
// with, shown and copied. Its buttons are those of a form (`swapped_forms.js`), whose
// answer draws the tab again.
import { notices } from 'kotbo/notices';
import { read } from 'kotbo/read';

const HIDDEN_TOKEN = '•'.repeat(32);
const COPIED_FOR = 1500;

let root;
let said;
let token = '';
// Still shown once it is renewed.
let isTokenShown = false;
document.addEventListener('kotbo:leaves', () => { isTokenShown = false; });

const dataUrl = () => (token ? `${location.origin}/api/public/widget-data?token=${token}` : '');
const iosParameter = () => `${token}|${location.origin}`;

function showToken() {
  const shown = root.querySelector('[data-token-shown]');
  if (!shown) return;
  shown.textContent = isTokenShown ? token || '-' : HIDDEN_TOKEN;
  root.querySelector('[data-shows-token]').textContent = isTokenShown ? said.pwp_hide : said.pwp_show;
  root.querySelector('[data-ios-parameter]').textContent = iosParameter();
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
    await navigator.clipboard.writeText(await read('/kotbo-widget-discord-v2.js', { as: 'text', cache: 'no-store' }));
    notices.success(said.pwp_script_copied);
  } catch {
    notices.error(said.pwp_script_copy_failed);
  }
  button.disabled = false;
  label.textContent = usual;
}

function clicked({ target }) {
  const button = target.closest('button');
  if (!button) return;
  if (button.dataset.copies) copy(button);
  else if ('copiesScript' in button.dataset) copyScript(button);
  else if ('showsToken' in button.dataset) {
    isTokenShown = !isTokenShown;
    showToken();
  }
}

function dress(page) {
  const found = page.querySelector('.us-widget');
  if (!found || found === root) return;
  root = found;
  said = JSON.parse(root.dataset.said);
  token = root.dataset.token;
  root.addEventListener('click', clicked);
  // The keys of a Mac, where the page says those of a PC.
  if (/Mac|iPhone|iPad|iPod/.test(navigator.platform || navigator.userAgent || '')) {
    for (const keys of root.querySelectorAll('[data-on-apple]')) keys.textContent = keys.dataset.onApple;
  }
  showToken();
}
dress(document);
document.addEventListener('kotbo:added', ({ target }) => dress(target));
