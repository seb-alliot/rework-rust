// Where the member is in the setup, and what they answered. The browser keeps it at
// each click, so that the setup never waits for the network; the server gets a copy a
// second later, to go on from another device. `shell.js` draws again at each change.
import { onPage } from 'kotbo/page';
import { send } from 'kotbo/send';

/** What `pages/dashboard/onboarding/mod.rs` gives: `Setup`. */
export let setup;

/** Where the browser keeps the answers for that server. */
let key;
/** The steps by their key. */
let byKey;
/** The answers. */
let state;

const SAVE_AFTER = 1000;
/** Those of an older setup, still counted as done. */
const RETIRED = ['welcome', 'identity', 'map-staff', 'map-tickets', 'map-welcome', 'map-stats', 'map-text', 'map-fun', 'map-voice', 'recap'];

/** A question of a new step is added here, `null` until it is answered. */
const NOTHING = {
  step: 'kind',
  kind: null,
  // Not picked yet: those usual for the kind of server.
  tracks: null,
  theme: null,
  structured: null,
  mapping: null,
  moderation: null,
  panelColor: null,
  rhythm: null,
  currencyName: null,
  currencyEmoji: null,
  economyRhythm: null,
  shopKeys: null,
  retention: null,
  logChannelId: null,
  staffRoleIds: null,
  staffAlertChannelId: null,
  questKeys: null,
  dropRhythm: null,
  dropChannelId: null,
  mcpScope: null,
  startedAt: null,
  express: false,
  done: [],
};

/* What was kept, by this version or an older one. */

const isObject = (value) => Boolean(value) && typeof value === 'object' && !Array.isArray(value);
const textsIn = (value) => (Array.isArray(value) ? value.filter((one) => typeof one === 'string') : null);

/** A step that is gone leads to the one that replaced it. */
function stepToResume(step) {
  if (byKey.has(step)) return step;
  if (typeof step !== 'string') return 'kind';
  if (step.startsWith('map-')) return 'map-access';
  return { identity: 'theme', recap: 'checkout' }[step] ?? 'kind';
}

function cleanMapping(value) {
  if (!isObject(value)) return null;
  const clean = {};
  for (const [key, decision] of Object.entries(value)) {
    if (!['adopt', 'create', 'skip'].includes(decision?.mode)) continue;
    const id = typeof decision.id === 'string' && /^\d{5,25}$/.test(decision.id) ? decision.id : null;
    // Taking over nothing in particular would be refused by the bot.
    if (decision.mode === 'adopt' && !id) clean[key] = { mode: 'create', id: null };
    else clean[key] = { mode: decision.mode, id, ...(decision.auto === true ? { auto: true } : {}) };
  }
  return Object.keys(clean).length ? clean : null;
}

function cleaned(kept) {
  if (!isObject(kept)) return { ...NOTHING };
  return {
    ...NOTHING,
    ...kept,
    step: stepToResume(kept.step),
    tracks: textsIn(kept.tracks),
    shopKeys: textsIn(kept.shopKeys),
    staffRoleIds: textsIn(kept.staffRoleIds),
    questKeys: textsIn(kept.questKeys),
    structured: typeof kept.structured === 'boolean' ? kept.structured : null,
    mapping: cleanMapping(kept.mapping),
    express: kept.express === true,
    done: (textsIn(kept.done) ?? []).filter((step) => byKey.has(step) || RETIRED.includes(step)),
  };
}

function keptHere() {
  try {
    return cleaned(JSON.parse(localStorage.getItem(key)));
  } catch {
    return { ...NOTHING };
  }
}

/** The one that went the furthest: two browsers' clocks don't agree, the steps done do. */
function furthest() {
  const [here, there] = [keptHere(), cleaned(setup.saved)];
  return there.done.length > here.done.length ? there : here;
}

/* What is told and written. */

const followers = new Set();
let isTelling = false;

/** Calls who follows this visit, once for all that changes together. */
export function tell() {
  if (isTelling) return;
  isTelling = true;
  queueMicrotask(() => {
    isTelling = false;
    for (const follower of followers) follower();
  });
}

let waiting = null;
let sending = Promise.resolve();

/** Sends what waits, if anything; done once all that was sent has arrived. */
function saveNow() {
  if (waiting !== null) {
    clearTimeout(waiting);
    waiting = null;
    const sent = send('PUT', `${setup.api}/onboarding/state`, { state }).catch((error) => console.warn(error));
    sending = Promise.all([sending, sent]);
  }
  return sending;
}

function change(changes) {
  state = { ...state, ...changes };
  try {
    localStorage.setItem(key, JSON.stringify(state));
  } catch {
    // Private browsing or no room left: it holds for this visit.
  }
  clearTimeout(waiting);
  waiting = setTimeout(saveNow, SAVE_AFTER);
  tell();
}

addEventListener('pagehide', saveNow);
document.addEventListener('kotbo:leaves', saveNow);

/* The steps. */

function stepsFor(tracks, isExpress) {
  const applies = ({ requires, track, isInExpress }) => (requires === null || (requires === 'structured' ? state.structured === true : requires === (state.kind ?? 'new')))
    && (track === null || tracks.includes(track))
    && (isInExpress || !isExpress);
  return setup.steps.filter(applies).map(({ key }) => key);
}

export const usualTracks = (kind) => setup.tracks.filter(({ usual }) => usual.includes(kind)).map(({ key }) => key);

/** The steps a track adds, whether it is picked or not. */
export const stepsOf = (track) => stepsFor([track], false).filter((key) => byKey.get(key).track === track);

export const wizard = {
  /** Every answer, as it was given: `null` until then. To change with `answer`. */
  get answers() { return state; },
  get step() { return state.step; },
  /** The step as the server describes it: its `label`, `phase`, `screen`… */
  get here() { return byKey.get(state.step); },
  get kind() { return state.kind ?? 'new'; },
  get isKindKnown() { return state.kind !== null; },
  get theme() { return state.theme ?? 'communaute'; },
  get isStructured() { return state.structured === true; },
  get mapping() { return state.mapping ?? {}; },
  get tracks() { return state.tracks ?? usualTracks(this.kind); },
  get isExpress() { return state.express; },
  /** The steps the member goes through. */
  get steps() { return stepsFor(this.tracks, state.express); },
  get index() { return this.steps.indexOf(state.step); },
  get isFirst() { return this.index <= 0; },
  get minutes() { return state.startedAt ? Math.max(1, Math.round((Date.now() - state.startedAt) / 60_000)) : 1; },

  isDone: (step) => state.done.includes(step),
  follow: (follower) => followers.add(follower),
  saveNow,

  answer: change,
  goTo: (step) => change({ step }),

  next() {
    const { steps, index } = this;
    // A step that is no longer part of the setup: from its start again.
    if (index < steps.length - 1) change({ step: index < 0 ? steps[0] : steps[index + 1] });
  },

  back() {
    const { steps, index } = this;
    if (index > 0) change({ step: steps[index - 1] });
  },

  markDone(step) {
    if (!this.isDone(step)) change({ done: [...state.done, step] });
  },

  /** What a step does once its answers are written. Asked twice, it moves once. */
  complete(step) {
    this.markDone(step);
    if (state.step === step) this.next();
  },

  decide(key, decision) {
    change({ mapping: { ...this.mapping, [key]: decision } });
  },

  /** `toFirstOf`: opens the first step left to do of that track. */
  setTracks(tracks, { isExpress = false, toFirstOf } = {}) {
    change({ tracks: [...tracks], express: isExpress });
    if (toFirstOf) {
      const first = this.steps.find((step) => !this.isDone(step) && byKey.get(step).track === toFirstOf);
      if (first) this.goTo(first);
    } else if (this.index < 0) {
      this.goTo('tracks');
    }
  },

  /** Skips `step`, found to be done already, and those before it. */
  resumeAfter(step) {
    this.markDone(step);
    const { steps, index } = this;
    const at = steps.indexOf(step);
    if (at >= 0 && at >= index && at < steps.length - 1) this.goTo(steps[at + 1]);
  },
};

// Before those that import it: they find the setup of their page.
onPage('[data-onboarding]', (page) => {
  setup = JSON.parse(page.dataset.setup);
  key = `kotbo-wizard-${setup.guildId}`;
  byKey = new Map(setup.steps.map((step) => [step.key, step]));
  followers.clear();
  state = furthest();
  if (!state.startedAt) change({ startedAt: Date.now() });
});
