// What some blocks show by themselves: the time it is, and notes kept on this device.
const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
const CLOCK = {
  time: (now) => now.toLocaleTimeString(LANGUAGE),
  date: (now) => now.toLocaleDateString(LANGUAGE, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }),
};

export function tick(grid) {
  const now = new Date();
  for (const part of grid.querySelectorAll('[data-clock]')) part.textContent = CLOCK[part.dataset.clock](now);
}

export function fillNotes(grid) {
  for (const notes of grid.querySelectorAll('[data-kept-as]')) notes.value = localStorage.getItem(notes.dataset.keptAs) ?? '';
}

export function keepNotes(grid) {
  grid.addEventListener('input', ({ target }) => {
    if (target.dataset.keptAs) localStorage.setItem(target.dataset.keptAs, target.value);
  });
}
