// The choices of the account menu: theme and language. The keys are
// the Svelte dashboard's, which then opens with the same ones.
import { onPage, onPart } from 'kotbo/page';
import { read } from 'kotbo/read';

const YEAR = 365 * 24 * 60 * 60;

function showTheme() {
  const theme = document.documentElement.classList.contains('dark') ? 'dark' : 'light';
  for (const button of document.querySelectorAll('[data-theme-choice]')) {
    button.setAttribute('aria-pressed', String(button.dataset.themeChoice === theme));
  }
}

function chooseTheme(theme) {
  localStorage.setItem('kotbo_theme', theme);
  // A picked preset leaves its own colors on the page: all the looks again.
  window.kotboLooks.apply();
  showTheme();
}

function chooseLanguage(language) {
  const secure = location.protocol === 'https:' ? '; secure' : '';
  document.cookie = `lang=${language}; path=/; max-age=${YEAR}; samesite=lax${secure}`;
  localStorage.setItem('PARAGLIDE_LOCALE', language);
  location.reload();
}

document.addEventListener('click', ({ target }) => {
  const theme = target.closest('[data-theme-choice]');
  const language = target.closest('[data-language-choice]');
  if (theme) chooseTheme(theme.dataset.themeChoice);
  else if (language) chooseLanguage(language.dataset.languageChoice);
});

/** What leads to Kotbo itself, but on the domain of a server with its own bot. */
async function showLinksOfKotbo() {
  try {
    const { isWhiteLabel } = await read('/api/branding');
    for (const link of document.querySelectorAll('[data-of-kotbo]')) link.hidden = isWhiteLabel;
  } catch {
    // They stay hidden.
  }
}
onPart('.topbar', (bar) => {
  showTheme();
  bar.querySelector('[popovertarget="account-menu"]')?.addEventListener('pointerover', showLinksOfKotbo, { once: true });
  bar.querySelector('#account-menu')?.addEventListener('toggle', showLinksOfKotbo, { once: true });
});
// The sheets of a phone have the same choices, and come later.
document.addEventListener('kotbo:phone-sheets', showTheme);

// `/` opens the same server next time, and so does the Svelte dashboard.
onPage('body[data-guild]', ({ dataset: { guild } }) => {
  localStorage.setItem('kotbo_guild_id', guild);
  sessionStorage.removeItem('kotbo_team_return');
});
