// The choices of the account menu: theme, language, signing out. The keys are
// the Svelte dashboard's, which then opens with the same ones.
import { send } from 'kotbo/send';

const YEAR = 365 * 24 * 60 * 60;

function showTheme() {
  const theme = document.documentElement.classList.contains('dark') ? 'dark' : 'light';
  for (const button of document.querySelectorAll('[data-theme-choice]')) {
    button.setAttribute('aria-pressed', String(button.dataset.themeChoice === theme));
  }
}

function chooseTheme(theme) {
  localStorage.setItem('kotbo_theme', theme);
  document.documentElement.classList.toggle('dark', theme === 'dark');
  showTheme();
}

function chooseLanguage(language) {
  const secure = location.protocol === 'https:' ? '; secure' : '';
  document.cookie = `lang=${language}; path=/; max-age=${YEAR}; samesite=lax${secure}`;
  localStorage.setItem('PARAGLIDE_LOCALE', language);
  location.reload();
}

async function signOut() {
  try {
    await send('POST', '/api/auth/logout');
    location.assign('/login');
  } catch {
    alert(document.body.dataset.saveFailed);
  }
}

document.addEventListener('click', ({ target }) => {
  const theme = target.closest('[data-theme-choice]');
  const language = target.closest('[data-language-choice]');
  if (theme) chooseTheme(theme.dataset.themeChoice);
  else if (language) chooseLanguage(language.dataset.languageChoice);
  else if (target.closest('[data-signs-out]')) signOut();
});
showTheme();
