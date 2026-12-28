// The welcome of the dashboard (`guided_tour.html`): once by server, and again from
// `data-replays-tour`. What it keeps has the key and the shape of the Svelte dashboard.
import { read } from 'kotbo/read';

const USUAL = {
  welcomeSeen: false,
  checklistDismissed: false,
  checklistMinimized: true,
  completedTasks: [],
  completedSetupTasks: [],
  activeTab: 'discover',
  visitedPages: [],
  startedAt: 0,
};

const tour = document.getElementById('guided-tour');
const { guild } = document.body.dataset;
const KEY = `onboarding-${guild}`;

function kept(key) {
  try {
    return JSON.parse(localStorage.getItem(key));
  } catch {
    return null;
  }
}

/** Those of an older tour have seen this one. */
function readState() {
  const state = kept(KEY);
  if (state) return { ...USUAL, ...state };
  const older = [kept('tutorial-progress'), kept(`tutorial-${guild}`)];
  const seen = older.find((one) => one?.completed || one?.dismissed || one?.seen);
  if (!seen) return { ...USUAL };
  return { ...USUAL, welcomeSeen: true, checklistDismissed: true, startedAt: seen.startedAt ?? Date.now(), completedAt: seen.completedAt ?? Date.now() };
}

function keep(state) {
  try {
    localStorage.setItem(KEY, JSON.stringify(state));
  } catch {
    // Without storage, it comes back with the next page.
  }
}

/** The logo of a server with its own bot. */
async function showLogo() {
  try {
    const { logoUrl } = await read('/api/branding');
    if (logoUrl) tour.querySelector('[data-tour-logo]').src = logoUrl;
  } catch {
    // Kotbo's stays.
  }
}

function open() {
  if (tour.open) return;
  showLogo();
  tour.showModal();
}

/** From its buttons, from Escape or from around it. */
tour.addEventListener('close', () => keep({ ...readState(), welcomeSeen: true, checklistMinimized: false }));
tour.addEventListener('click', ({ target }) => {
  if (target === tour || target.closest('[data-ends-tour]')) tour.close();
});
document.addEventListener('click', ({ target }) => {
  if (!target.closest('[data-replays-tour]')) return;
  keep({ ...USUAL, startedAt: Date.now() });
  open();
});

if (guild) {
  const state = readState();
  if (!state.welcomeSeen && !state.startedAt) {
    keep({ ...state, startedAt: Date.now() });
    open();
  }
}
