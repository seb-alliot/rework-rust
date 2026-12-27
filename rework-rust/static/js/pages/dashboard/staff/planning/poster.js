// The events of a month in an image. It is an SVG that stands alone, with HTML in
// it: shown as an image it runs no script and loads nothing from elsewhere, so
// that the member's own CSS touches neither the page nor another server. The
// preview and the PNG are the same drawing.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { instantIn, writtenIn } from 'kotbo/zoned-time';

const WIDTH = 1400;
const BANNER_HEIGHT = 320;
const TITLE_HEIGHT = 140;
const WEEKDAY_HEIGHT = 44;
const ROW_HEIGHT = 170;
const EVENTS_BY_DAY = 4;
/** What a canvas can hold. */
const LARGEST = 16_000;
const DAY = 86_400_000;
const PATIENCE = 200;

const BASE_CSS = `
.poster{box-sizing:border-box;width:100%;height:100%;display:flex;flex-direction:column;background-color:#1e1f22;color:#f2f3f5;font-family:system-ui,-apple-system,"Segoe UI",Roboto,sans-serif}
.poster *{box-sizing:border-box;margin:0;padding:0}
.banner{flex:none;display:flex;align-items:flex-end;padding:32px 40px}
.title{font-size:52px;font-weight:800;line-height:1.1;text-shadow:0 2px 12px rgba(0,0,0,.65)}
.grid{flex:1;min-height:0;display:grid;grid-template-columns:repeat(7,minmax(0,1fr));grid-template-rows:${WEEKDAY_HEIGHT}px;grid-auto-rows:minmax(0,1fr);gap:6px;padding:20px 32px 32px}
.weekday{align-self:center;text-align:center;font-size:17px;font-weight:700;text-transform:uppercase;text-shadow:0 1px 4px rgba(0,0,0,.7)}
.day{overflow:hidden;display:flex;flex-direction:column;gap:4px;padding:8px;border-radius:12px;background:rgba(30,31,34,.78);border:1px solid rgba(255,255,255,.1)}
.day.out{opacity:.35}
.num{font-size:19px;font-weight:700}
.event{flex:none;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;padding:2px 7px;border-radius:6px;font-size:14px;line-height:20px;font-weight:600;background:#5865f2;color:#fff}
.event.giveaway{background:#c026d3}
.more{font-size:13px;font-weight:700;opacity:.8}
`;

const { lang } = document.documentElement;
onPage('[data-poster]', (part, signal) => {
  const { zone, reads } = part.dataset;
  const texts = JSON.parse(part.dataset.texts);
  const field = (name) => part.querySelector(`[name="${name}"]`);
  const preview = part.querySelector('img.plan-poster__preview');
  // In a window of the planning, or on a page of its own.
  const dialog = part.closest('dialog');
  const save = (dialog ?? part).querySelector('[data-downloads]');
  const key = `kotbo.eventPoster.${document.body.dataset.guild}`;

  let month;
  let items = [];
  let turn = 0;

  /** Text safe in XML: a control character or half a pair breaks the whole. */
  const xml = (text) => text
    .replace(/[^\t\n\r\u{20}-\u{D7FF}\u{E000}-\u{FFFD}\u{10000}-\u{10FFFF}]/gu, '')
    .replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');

  const dayOf = (time) => new Date(time).toISOString().slice(0, 10);

  /** The days of the weeks of `month`, from Monday: `2026-12-21`. */
  function daysOf(shown) {
    const first = Date.parse(`${shown}-01`);
    const last = new Date(first);
    last.setUTCMonth(last.getUTCMonth() + 1, 0);
    const before = (new Date(first).getUTCDay() + 6) % 7;
    const count = Math.ceil((before + last.getUTCDate()) / 7) * 7;
    return Array.from({ length: count }, (_, index) => dayOf(first + (index - before) * DAY));
  }

  const monthName = () => new Intl.DateTimeFormat(lang, { month: 'long', year: 'numeric', timeZone: 'UTC' }).format(Date.parse(`${month}-01`));

  // Only images held in the page, and nothing that would leave `url("…")`.
  const imageRule = (selector, source) => (/^data:image\/[a-z+.-]+;base64,[A-Za-z0-9+/=]+$/.test(source ?? '')
    ? `${selector}{background-image:url("${source}");background-size:cover;background-position:center}` : '');

  const settings = () => ({
    title: field('title').value,
    css: field('css').value,
    giveaways: field('giveaways')?.checked ?? false,
    banner: JSON.parse(field('banner').value),
    background: JSON.parse(field('background').value),
  });

  function drawing() {
    const { title, css, giveaways, banner, background } = settings();
    const header = banner ? BANNER_HEIGHT : TITLE_HEIGHT;
    const days = daysOf(month);
    const height = header + WEEKDAY_HEIGHT + (days.length / 7) * (ROW_HEIGHT + 6) + 52;
    const weekday = new Intl.DateTimeFormat(lang, { weekday: 'short', timeZone: 'UTC' });
    const time = new Intl.DateTimeFormat(lang, { hour: '2-digit', minute: '2-digit', timeZone: zone });
    // An image is shared: neither a draft nor what is the staff's goes on it.
    const events = items
      .filter(({ kind, meta }) => (kind === 'server_event' && meta?.status !== 'DRAFT') || (kind === 'giveaway' && giveaways))
      .map((item) => {
        const start = new Date(item.start);
        // An end at midnight sharp doesn't open the next day.
        const end = item.end ? new Date(Math.max(start, new Date(item.end) - 1)) : start;
        return { ...item, start, first: writtenIn(zone, start).slice(0, 10), last: writtenIn(zone, end).slice(0, 10) };
      })
      .sort((one, other) => one.start - other.start);

    const cells = days.map((day) => {
      const number = `<span class="num">${Number(day.slice(8))}</span>`;
      if (!day.startsWith(month)) return `<div class="day out">${number}</div>`;
      const today = events.filter(({ first, last }) => first <= day && day <= last);
      const shown = today.length > EVENTS_BY_DAY ? today.slice(0, EVENTS_BY_DAY - 1) : today;
      const lines = shown.map(({ kind, title: name, start, first }) => `<div class="event ${xml(kind)}">${xml(first === day ? `${time.format(start)} ${name}` : name)}</div>`);
      if (shown.length < today.length) lines.push(`<div class="more">+${today.length - shown.length}</div>`);
      return `<div class="day">${number}${lines.join('')}</div>`;
    });
    const style = [BASE_CSS, `.banner{height:${header}px}`, imageRule('.poster', background), imageRule('.banner', banner), css].join('\n');
    const heading = title.trim() || texts.title.replace('{month}', monthName());
    const body = `<div xmlns="http://www.w3.org/1999/xhtml" class="poster"><style>${xml(style)}</style><div class="banner"><div class="title">${xml(heading)}</div></div><div class="grid">${days.slice(0, 7).map((day) => `<div class="weekday">${xml(weekday.format(Date.parse(day)))}</div>`).join('')}${cells.join('')}</div></div>`;
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${WIDTH}" height="${height}"><foreignObject width="100%" height="100%">${body}</foreignObject></svg>`;
    return { source: `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`, height };
  }

  function show() {
    part.querySelector('[data-shown-month]').textContent = monthName();
    field('title').placeholder = texts.title.replace('{month}', monthName());
    preview.src = drawing().source;
  }

  /** The settings stay in this browser; the images may be too large for it. */
  function keep() {
    const all = settings();
    const note = part.querySelector('[data-not-remembered]');
    const { banner, background, ...light } = all;
    note.hidden = true;
    try {
      localStorage.setItem(key, JSON.stringify(all));
    } catch {
      note.hidden = false;
      try {
        localStorage.setItem(key, JSON.stringify(light));
      } catch {
        // Nothing can be kept here.
      }
    }
  }

  async function read() {
    const asked = ++turn;
    save.disabled = true;
    show();
    const days = daysOf(month);
    const span = new URLSearchParams({
      start: instantIn(zone, days[0]).toISOString(),
      end: new Date(instantIn(zone, dayOf(Date.parse(days.at(-1)) + DAY)) - 1).toISOString(),
    });
    const found = await fetch(`${reads}?${span}`).then((response) => (response.ok ? response.json() : null)).catch(() => null);
    if (asked !== turn) return;
    items = found?.items ?? [];
    part.querySelector('[data-poster-failed]').hidden = Boolean(found);
    save.disabled = !found;
    show();
  }

  async function download() {
    const { source, height } = drawing();
    const image = new Image();
    image.src = source;
    await image.decode();
    // Twice as large, to stay sharp once shared.
    const scale = Math.min(2, LARGEST / Math.max(WIDTH, height));
    const canvas = Object.assign(document.createElement('canvas'), { width: Math.ceil(WIDTH * scale), height: Math.ceil(height * scale) });
    const context = canvas.getContext('2d');
    context.scale(scale, scale);
    context.drawImage(image, 0, 0);
    const file = await new Promise((resolve) => { canvas.toBlob(resolve, 'image/png'); });
    if (!file) throw new Error('The image is empty');
    const link = Object.assign(document.createElement('a'), { href: URL.createObjectURL(file), download: `${texts.file} ${monthName()}.png` });
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  }

  function restore() {
    let kept = {};
    try {
      kept = JSON.parse(localStorage.getItem(key)) ?? {};
    } catch {
      // Left by something else: as if it were empty.
    }
    field('title').value = kept.title ?? '';
    field('css').value = kept.css ?? '';
    if (field('giveaways')) field('giveaways').checked = Boolean(kept.giveaways);
    for (const name of ['banner', 'background']) {
      field(name).value = JSON.stringify(kept[name] || null);
      field(name).dispatchEvent(new Event('kotbo:filled'));
    }
  }

  /** It opens on the month of the planning, then turns by itself. */
  function open() {
    month = part.dataset.month;
    read();
  }
  if (dialog) {
    document.addEventListener('click', ({ target }) => {
      if (target.closest('[data-opens="plan-poster"]')) open();
    }, { signal });
  }
  part.addEventListener('click', ({ target }) => {
    const turns = target.closest('[data-turns]')?.dataset.turns;
    if (!turns) return;
    const next = new Date(`${month}-01`);
    next.setUTCMonth(next.getUTCMonth() + Number(turns));
    month = dayOf(next).slice(0, 7);
    read();
  });
  let timer;
  for (const kind of ['input', 'change']) {
    part.addEventListener(kind, () => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        show();
        keep();
      }, PATIENCE);
    });
  }
  save.addEventListener('click', async () => {
    save.disabled = true;
    await download().catch(() => notices.error(texts.failed));
    save.disabled = false;
  });
  restore();
  if (!dialog) open();
});
