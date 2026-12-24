// `components/seasonal/winter_sky.html`. The sleigh crosses the top of the screen in 2.5 s,
// every 3 minutes (every minute on the 24th and 25th of December, with a trail of stars),
// at a height and in a direction drawn each time. It drops three gifts on its way, and one
// more when it is clicked, which unlocks a secret achievement for good. A firework goes off
// every 1.4 s from the 31st of December, 6 p.m., to the 1st of January, 2 a.m. The times are
// those of where the browser is.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

/** As long as the animation `winter-sky-pass`. */
const CROSSING_MS = 2500;
const FIRST_PASS_MS = 15_000;
const BURST_EVERY_MS = 1400;
/** The middle of the sleigh in its drawing, where the gifts fall from. */
const SLEIGH_MIDDLE_PX = 16 * 4;
const GIFT_COLUMNS = [0.25, 0.5, 0.75];
const GIFT_COLORS = [['#2e7d32', '#e0b030'], ['#1565c0', '#f5f5f5'], ['#c62828', '#e0b030'], ['#6a1b9a', '#e0b030']];
const SPARKS = ['#ff5252', '#ffd740', '#69f0ae', '#40c4ff', '#e040fb'];

const DECEMBER = 11;
const JANUARY = 0;
const upTo = (count) => Math.floor(Math.random() * count);

const isChristmas = (date) => date.getMonth() === DECEMBER && [24, 25].includes(date.getDate());
function isNewYearsEve(date) {
  if (date.getMonth() === DECEMBER && date.getDate() === 31) return date.getHours() >= 18;
  return date.getMonth() === JANUARY && date.getDate() === 1 && date.getHours() < 2;
}

const sky = document.querySelector('[data-winter-sky]');
const { secret, caught } = sky.dataset;
// One call for each page: the clicks after it change nothing.
let isAsked = false;

/** Puts one of the drawings in the sky, until its own animation ends. */
function fly(kind, values) {
  const flying = sky.querySelector(`template[data-flies="${kind}"]`).content.firstElementChild.cloneNode(true);
  for (const [name, value] of Object.entries(values)) flying.style.setProperty(name, value);
  flying.addEventListener('animationend', ({ target }) => target === flying && flying.remove());
  sky.append(flying);
  return flying;
}

function dropGift(sleigh, isReverse) {
  if (!sleigh.isConnected) return;
  const box = sleigh.querySelector('button').getBoundingClientRect();
  const [paper, ribbon] = GIFT_COLORS[upTo(GIFT_COLORS.length)];
  fly('gift', {
    '--left': `${isReverse ? box.right - SLEIGH_MIDDLE_PX : box.left + SLEIGH_MIDDLE_PX}px`,
    '--top': `${box.top + box.height * 0.6}px`,
    '--drift': isReverse ? '-40px' : '40px',
    '--paper': paper,
    '--ribbon': ribbon,
  });
}

async function catchSleigh() {
  if (isAsked || !secret) return;
  isAsked = true;
  // Without an answer the click does nothing more: it is only a wink.
  const answer = await send('POST', secret).catch(() => null);
  if (answer?.unlocked === true) notices.success(caught);
}

function pass() {
  const isReverse = Math.random() < 0.25;
  const sleigh = fly('sleigh', { '--top': `${6 + upTo(16)}vh` });
  sleigh.classList.toggle('is-reverse', isReverse);
  if (!isChristmas(new Date())) sleigh.querySelector('[data-stars]').remove();
  for (const column of GIFT_COLUMNS) setTimeout(dropGift, (isReverse ? 1 - column : column) * CROSSING_MS, sleigh, isReverse);
  sleigh.querySelector('button').addEventListener('click', () => {
    sleigh.querySelector('.winter-sky__says').hidden = false;
    dropGift(sleigh, isReverse);
    void catchSleigh();
  });
}

if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
  setTimeout(function again() {
    pass();
    setTimeout(again, isChristmas(new Date()) ? 60_000 : 180_000);
  }, FIRST_PASS_MS);
  setInterval(() => {
    if (isNewYearsEve(new Date())) fly('burst', { '--left': `${10 + upTo(80)}%`, '--top': `${5 + upTo(30)}%`, '--spark': SPARKS[upTo(SPARKS.length)] });
  }, BURST_EVERY_MS);
}
