// The roles left to put right after a change of the curve, and how far the bot is.
const box = document.querySelector('[data-resync]');
const WAIT = 3000;
const number = (value) => value.toLocaleString(document.documentElement.lang);
let timer;

function show({ pending, done, running }) {
  const [starts, stops, progress] = ['starts', 'stops', 'progress'].map((name) => box.querySelector(`[data-resync-${name}]`));
  box.hidden = !(pending > 0);
  box.querySelector('[data-resync-title]').textContent = box.dataset.title.replace('{count}', number(pending));
  progress.hidden = !running;
  progress.textContent = box.dataset.progress.replace('{done}', number(done)).replace('{total}', number(pending));
  if (starts) starts.hidden = running;
  if (stops) stops.hidden = !running;
  clearTimeout(timer);
  if (running) timer = setTimeout(follow, WAIT);
}

let status = JSON.parse(box.dataset.resync);

async function follow() {
  const answer = await fetch(box.dataset.asks).then((response) => (response.ok ? response.json() : null)).catch(() => null);
  if (answer) status = answer;
  show(status);
}

box.addEventListener('kotbo:written', (event) => {
  event.preventDefault();
  status = event.detail.answer ?? status;
  show(status);
});
show(status);
