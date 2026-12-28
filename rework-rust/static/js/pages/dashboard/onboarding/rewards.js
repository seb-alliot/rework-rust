// The sounds and the confetti of the setup. Both can be refused: the sound from the
// header, the confetti by the system (`prefers-reduced-motion`).
const KEY = 'kotbo-wizard-sound';
const VOLUMES = { step: 0.35, done: 0.45, error: 0.35 };
const COLORS = ['#00E5FF', '#5865F2', '#10B981', '#F59E0B', '#EC4899', '#8B5CF6'];
const LASTS = 2600;
const FADES = 400;

const addressOf = (name) => document.querySelector('[data-onboarding]')?.dataset[{ step: 'soundStep', done: 'soundDone', error: 'soundError' }[name]];
const players = new Map();

function isWanted() {
  try {
    return localStorage.getItem(KEY) !== 'off';
  } catch {
    return true;
  }
}

let isOn = isWanted();

/** `step`, `done` or `error`. */
export function play(name) {
  const address = isOn && addressOf(name);
  if (!address) return;
  if (!players.has(name)) players.set(name, Object.assign(new Audio(address), { volume: VOLUMES[name] }));
  const player = players.get(name);
  player.currentTime = 0;
  // Refused until the member did something in the page.
  player.play().catch(() => null);
}

export const sound = {
  get isOn() { return isOn; },
  toggle() {
    isOn = !isOn;
    try {
      localStorage.setItem(KEY, isOn ? 'on' : 'off');
    } catch {
      // It holds for this visit.
    }
    // Heard at once, or nothing tells that it is back.
    play('step');
  },
};

function particle({ width, height, originY, spread }) {
  const direction = -Math.PI / 2 + (Math.random() - 0.5) * 1.5 * spread;
  const speed = 7 + Math.random() * 9;
  return {
    x: width / 2 + (Math.random() - 0.5) * width * 0.35 * spread,
    y: height * originY,
    vx: Math.cos(direction) * speed,
    vy: Math.sin(direction) * speed,
    size: 5 + Math.random() * 6,
    spin: (Math.random() - 0.5) * 0.28,
    angle: Math.random() * Math.PI,
    color: COLORS[Math.floor(Math.random() * COLORS.length)],
  };
}

export function confetti({ count = 90, originY = 0.42, spread = 1 } = {}) {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  const canvas = Object.assign(document.createElement('canvas'), { className: 'onboarding-confetti', ariaHidden: 'true' });
  const pen = canvas.getContext('2d');
  if (!pen) return;
  const ratio = Math.min(devicePixelRatio || 1, 2);
  const [width, height] = [innerWidth, innerHeight];
  Object.assign(canvas, { width: width * ratio, height: height * ratio });
  pen.scale(ratio, ratio);
  document.body.append(canvas);

  const particles = Array.from({ length: count }, () => particle({ width, height, originY, spread }));
  const started = performance.now();

  requestAnimationFrame(function draw(now) {
    pen.clearRect(0, 0, width, height);
    const flying = particles.filter(({ y }) => y <= height + 40);
    for (const one of flying) {
      one.vy += 0.32;
      one.vx *= 0.992;
      one.x += one.vx;
      one.y += one.vy;
      one.angle += one.spin;
      pen.save();
      // They fade at the end rather than vanish.
      pen.globalAlpha = Math.min(1, Math.max(0, 1 - (now - started - (LASTS - FADES)) / FADES));
      pen.translate(one.x, one.y);
      pen.rotate(one.angle);
      pen.fillStyle = one.color;
      pen.fillRect(-one.size / 2, -one.size / 3, one.size, one.size * 0.62);
      pen.restore();
    }
    if (flying.length && now - started < LASTS) requestAnimationFrame(draw);
    else canvas.remove();
  });
}

/** A step is done. */
export const celebrateStep = () => play('step');

/** A whole phase is. */
export function celebratePhase() {
  play('step');
  confetti({ count: 46, originY: 0.3, spread: 0.7 });
}

/** The setup is. */
export function celebrateFinale() {
  play('done');
  confetti({ count: 140, originY: 0.5, spread: 1.4 });
  // A single burst falls too fast for a screen one stays on.
  setTimeout(() => confetti({ count: 90, originY: 0.35, spread: 1.8 }), 420);
}
