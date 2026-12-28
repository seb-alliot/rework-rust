// What a Wrapped tells, slide by slide: their order, color, music and time.
export const YEAR = 2026;
/** Beyond, the slides of the highest priority number are left out. */
const MAX_SLIDES = 15;

/** The versions of Kotbo out in the year, with their day. */
export const RELEASES = [
  ['1.0.0', '2026-04-02'], ['7.8', '2026-05-26'], ['7.18', '2026-05-31'], ['7.20', '2026-06-04'],
  ['9.0', '2026-07-22'], ['9.1', '2026-07-29'], ['9.2', '2026-08-14'], ['9.3', '2026-09-07'],
  ['9.3.1', '2026-09-13'], ['9.4', '2026-10-03'], ['9.5', '2026-10-24'], ['9.6', '2026-11-08'],
  ['10.0', '2026-11-20'], ['10.1', '2026-11-28'], ['10.1.1', '2026-11-29'], ['10.1.2', '2026-11-29'],
  ['10.1.3', '2026-11-30'], ['10.2', '2026-12-13'],
];

/** 0: always shown; the greater, the sooner a slide is left out. */
const PRIORITIES = {
  member: {
    intro: 0, messages: 1, voice: 3, streak: 8, peak: 2, favoriteChannel: 2, markdown: 6, emojis: 4,
    accomplices: 3, levels: 4, roles: 7, eventsGiveaways: 5, rpg: 5, staff: 5, personality: 0, end: 0,
  },
  server: {
    intro: 0, activity: 1, recordDay: 3, podium: 2, highlights: 3, eventsGiveaways: 4, rpg: 5, reactions: 5,
    markdown: 6, climate: 4, roles: 6, trophiesTalk: 3, trophiesShare: 4, unusedAssets: 5, staffSummary: 4, kotboMoved: 7, kotboUsed: 8, end: 0,
  },
  global: { servers: 1, totals: 1, topServer: 2, personality: 0 },
  staff: { teamReport: 1, firstResponse: 2, promotions: 3, absences: 3, arrivals: 4, meetingsTasks: 4, mvp: 2 },
};

const DEFAULT_SLIDE_MS = 7000;

const S = (accent, mood, extra = {}) => ({ accent, mood, ...extra });

const MEMBER_STYLE = {
  intro: S('violet', 'intro'),
  messages: S('violet', 'intro'),
  voice: S('cyan', 'intro'),
  streak: S('orange', 'chill'),
  peak: S('blue', 'chill'),
  favoriteChannel: S('orange', 'chill', { locked: true }),
  markdown: S('green', 'chill'),
  emojis: S('rose', 'chill'),
  accomplices: S('rose', 'douce', { up: true }),
  levels: S('blue', 'epique'),
  roles: S('violet', 'epique'),
  eventsGiveaways: S('cyan', 'epique'),
  rpg: S('green', 'epique'),
  staff: S('orange', 'douce'),
  personality: S('violet', 'epique', { dur: 8500 }),
  end: S('green', 'fete'),
};

const SERVER_STYLE = {
  intro: S('violet', 'intro'),
  activity: S('green', 'intro'),
  recordDay: S('orange', 'chill'),
  podium: S('blue', 'epique'),
  highlights: S('cyan', 'epique', { up: true }),
  eventsGiveaways: S('rose', 'epique'),
  rpg: S('green', 'epique'),
  reactions: S('orange', 'chill'),
  markdown: S('blue', 'chill'),
  climate: S('green', 'douce'),
  roles: S('violet', 'douce'),
  trophiesTalk: S('orange', 'epique', { up: true }),
  trophiesShare: S('rose', 'epique', { up: true }),
  unusedAssets: S('cyan', 'chill'),
  staffSummary: S('rose', 'douce'),
  kotboMoved: S('violet', 'epique', { cine: true }),
  kotboUsed: S('cyan', 'douce', { cine: true, up: true }),
  end: S('violet', 'fete', { dur: 9000 }),
};

const GLOBAL_STYLE = {
  servers: S('blue', 'intro'),
  totals: S('green', 'epique'),
  topServer: S('orange', 'epique'),
  personality: S('violet', 'fete'),
};

const STAFF_STYLE = {
  teamReport: S('cyan', 'chill'),
  firstResponse: S('green', 'chill'),
  promotions: S('violet', 'epique', { up: true }),
  absences: S('blue', 'douce'),
  arrivals: S('rose', 'douce'),
  meetingsTasks: S('orange', 'chill'),
  mvp: S('orange', 'epique'),
};

function capByPriority(slides, max = MAX_SLIDES) {
  const kept = slides.slice();
  const dropped = [];
  while (kept.length > max) {
    let worst = -1;
    kept.forEach((slide, i) => {
      if (slide.priority && (worst < 0 || slide.priority >= kept[worst].priority)) worst = i;
    });
    if (worst < 0) break;
    dropped.push(kept.splice(worst, 1)[0]);
  }
  return { kept, dropped };
}

function toItems(
  slides,
  styles,
  priorities,
) {
  const seen = new Set();
  const items = [];
  for (const slide of slides) {
    const style = styles[slide.id];

    if (!style || seen.has(slide.id)) continue;
    seen.add(slide.id);
    items.push({ key: slide.id, id: slide.id, priority: priorities[slide.id] ?? slide.priority, data: slide.data, ...style });
  }
  return capByPriority(items).kept;
}

export function memberStory(snapshot) {
  if (snapshot.small) return smallStory();
  return { route: 'member', items: toItems(snapshot.slides, MEMBER_STYLE, PRIORITIES.member) };
}

export function serverStory(snapshot) {
  if (snapshot.small) return smallStory();
  return { route: 'server', items: toItems(snapshot.slides, SERVER_STYLE, PRIORITIES.server) };
}

/** Without a server above the threshold, the one of a small server. */
export function globalStory(snapshot) {
  const items = toItems(snapshot.slides, GLOBAL_STYLE, PRIORITIES.global);
  return items.length ? { route: 'global', items } : smallStory();
}

/** The team's, then the sheet of `viewerId` if they have one. */
export function staffStory(snapshot, viewerId) {
  const items = toItems(snapshot.slides, STAFF_STYLE, PRIORITIES.staff);
  const sheet = snapshot.sheets[viewerId];
  if (sheet) items.push({ key: 'sheet', id: 'sheet', priority: 0, data: sheet, ...S('violet', 'fete', { up: true }) });
  return { route: 'staff', items };
}

function smallStory() {
  return { route: 'small', items: [{ key: 'small', id: 'small', priority: 0, data: null, ...S('violet', 'douce', { dur: 0 }) }] };
}

export function slideDuration(item) {
  return item.dur ?? DEFAULT_SLIDE_MS;
}

export function nextIndex(index, count) {
  return index + 1 >= count ? null : index + 1;
}

export const prevIndex = (index) => Math.max(0, index - 1);

export function barProgress(barIndex, current, elapsed, duration) {
  if (barIndex < current) return 1;
  if (barIndex > current) return 0;
  return duration > 0 ? Math.min(1, elapsed / duration) : 0;
}

export function tapDirection(x, left, width) {
  return x - left < width * 0.33 ? 'prev' : 'next';
}

export function swipeCloses(dy, ms) {
  return dy > 120 || (dy > 40 && dy / ms > 0.5);
}

const BEAT_MS = 60000 / 134;

export function trailerStory() {
  const t = (id, accent, beats) => ({
    key: id, id, priority: 0, data: null, accent, mood: 'intro', cine: true, dur: Math.round(BEAT_MS * beats),
  });
  return {
    route: 'trailer',
    items: [t('hook', 'violet', 12), t('shield', 'rose', 8), t('site', 'cyan', 8), t('ident', 'violet', 8), t('tickets', 'blue', 8), t('dash', 'green', 8), t('tournaments', 'rose', 8), t('end', 'orange', 20)],
  };
}
