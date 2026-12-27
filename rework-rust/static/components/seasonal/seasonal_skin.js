// The ornaments of the season (`pages/seasonal_skin.html`), in December, around Easter and
// at Halloween, unless the member turned them off, or the animations, or asked their system
// for less movement. The first page of a season offers to turn them off.
const DAY = 86_400_000;
/** The season whose notice was answered, under the key of the Svelte dashboard. */
const NOTICE_KEY = 'kotbo_season_notice';
const PREFERENCES_KEY = 'kotbo_prefs';

/** Easter Sunday (Meeus), as `easterUtc` of `packages/shared`. */
function easterOf(year) {
  const a = year % 19;
  const b = Math.floor(year / 100);
  const c = year % 100;
  const h = (19 * a + b - Math.floor(b / 4) - Math.floor((b - Math.floor((b + 8) / 25) + 1) / 3) + 15) % 30;
  const l = (32 + 2 * (b % 4) + 2 * Math.floor(c / 4) - h - (c % 4)) % 7;
  const m = Math.floor((a + 11 * h + 22 * l) / 451);
  const rest = h + l - 7 * m + 114;
  return Date.UTC(year, Math.floor(rest / 31) - 1, (rest % 31) + 1);
}

function seasonOf(now) {
  const [year, month, day] = [now.getUTCFullYear(), now.getUTCMonth() + 1, now.getUTCDate()];
  if (month === 12 || (month === 1 && day <= 6)) return 'winter';
  if (month === 10 && day >= 24) return 'halloween';
  const easter = easterOf(year);
  const today = Date.UTC(year, month - 1, day);
  return today >= easter - 7 * DAY && today <= easter + DAY ? 'easter' : null;
}

/** Always at the same places: nothing jumps from a page to the next. */
function place(ornament, at) {
  ornament.style.left = `${(at * 37 + 11) % 100}%`;
  ornament.style.fontSize = `${10 + ((at * 3) % 8)}px`;
  ornament.style.animationDuration = `${18 + ((at * 5) % 14)}s`;
  ornament.style.animationDelay = `${-((at * 7.3) % 24)}s`;
  ornament.style.setProperty('--drift', `${((at % 5) - 2) * 12}px`);
}

async function dress(season) {
  const response = await fetch(`/seasonal-skin/${season}`).catch(() => null);
  if (!response?.ok || response.redirected) return;
  const drawn = new DOMParser().parseFromString(await response.text(), 'text/html').querySelector('[data-seasonal-skin]');
  if (!drawn) return;
  const skin = document.adoptNode(drawn);
  [...skin.querySelector('.seasonal-skin').children].forEach(place);
  const notice = skin.querySelector('.seasonal-notice');
  notice.hidden = localStorage.getItem(NOTICE_KEY) === season;
  notice.addEventListener('click', ({ target }) => {
    const isOff = target.closest('[data-season-off]');
    if (!isOff && !target.closest('[data-season-kept]')) return;
    localStorage.setItem(NOTICE_KEY, season);
    notice.hidden = true;
    if (!isOff) return;
    localStorage.setItem(PREFERENCES_KEY, JSON.stringify({ ...window.kotboLooks.kept(PREFERENCES_KEY), seasonalSkin: false }));
    skin.remove();
  });
  document.body.append(skin);
  if (skin.querySelector('[data-winter-sky]')) await import('kotbo/winter-sky');
}

const season = seasonOf(new Date());
const { seasonalSkin = true, animationsEnabled = true } = window.kotboLooks.kept(PREFERENCES_KEY);
if (season && seasonalSkin && animationsEnabled && !matchMedia('(prefers-reduced-motion: reduce)').matches) dress(season);
