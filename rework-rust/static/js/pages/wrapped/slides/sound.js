// The music of a Wrapped: its tracks, the order they are heard in, what plays
// them and the control of their volume.
import { copyOf, told } from 'kotbo/wrapped-texts';

const CC4 = ['CC BY 4.0', 'https://creativecommons.org/licenses/by/4.0/'];
const CC0 = ['CC0 1.0', 'https://creativecommons.org/publicdomain/zero/1.0/'];
const CC2 = ['CC BY 2.0 FR', 'https://creativecommons.org/licenses/by/2.0/fr/'];
const INC = 'incompetech.com';
const IA = 'https://archive.org/details/';
const km = (title, isrc, mood) => ({
  title, artist: 'Kevin MacLeod', album: INC, license: CC4[0], licenseUrl: CC4[1],
  sourceUrl: `https://incompetech.com/music/royalty-free/index.html?isrc=${isrc}`, mood,
});
const lf = (title, album, ia, mood) => ({
  title, artist: 'Loyalty Freak Music', album, license: CC0[0], licenseUrl: CC0[1], sourceUrl: IA + ia, mood,
});
const up = (title, artist, slug, code, mood) => ({
  title, artist, album: 'Uppbeat', license: `Uppbeat (licence ${code})`, licenseUrl: 'https://uppbeat.io/terms-of-use',
  sourceUrl: `https://uppbeat.io/track/${slug}`, mood,
});
const jn = (title, mood) => ({
  title, artist: 'Juanitos', album: 'Exotica', license: CC2[0], licenseUrl: CC2[1], sourceUrl: `${IA}Exotica-5081`, mood,
});
const ROBOT = 'ROBOTDANCE';
const ROLLER = 'LoyaltyFreakMusic-ROLLERDISCODANCEDANCE';
const RNB = 'LoyaltyFreakMusic-INSTRUMENTALRBBEATSTOSINGORRAPON';
const POSITIVE = 'LoyaltyFreakMusicPOSITIVEATTITUDE20170920175908839';

const TRACKS = {
  funkorama: km('Funkorama', 'USUAN1100474', 'douce'),
  'getting-it-done': km('Getting it Done', 'USUAN1800004', 'douce'),
  'voxel-revolution': km('Voxel Revolution', 'USUAN2000025', 'chill'),
  pamgaea: km('Pamgaea', 'USUAN1300036', 'epique'),
  'rollin-at-5': km('Rollin at 5', 'USUAN1400029', 'epique'),
  'so-alive': lf('Everyone is so alive', 'ROBOT DANCE !', ROBOT, 'relais'),
  'after-party': lf('After Party', 'ROBOT DANCE !', ROBOT, 'chill'),
  'feels-good': lf('It feels good to be alive too', 'ROBOT DANCE !', ROBOT, 'chill'),
  'sweat-time': lf('Sweat Time !', 'ROLLER DISCO DANCE DANCE', ROLLER, 'relais'),
  'dance-robot': lf('Dance Robot ACTIVATE', 'ROLLER DISCO DANCE DANCE', ROLLER, 'relais'),
  sunglasses: lf('Sunglasses', 'Instrumental R&B beats to sing or rap on', RNB, 'epique'),
  'walking-shoes': lf('Walking Shoes', 'Instrumental R&B beats to sing or rap on', RNB, 'epique'),
  'summer-pride': lf('Summer Pride', 'Instrumental R&B beats to sing or rap on', RNB, 'epique'),
  'go-to-the-picnic': lf('Go to the Picnic', 'POSITIVE ATTITUDE !', POSITIVE, 'douce'),
  'hug-convoy': lf('Hug Convoy', 'POSITIVE ATTITUDE !', POSITIVE, 'douce'),
  'sweet-sun': lf('Sweet Sun', 'POSITIVE ATTITUDE !', POSITIVE, 'relais'),
  funkula: jn('Funkula', 'douce'),
  sambarama: jn('Sambarama', 'fete'),
  fade: up('Fade', 'Qube', 'qube/fade', '4O6QWE67QGPDGHUN', 'fete'),
  'neon-tears': up('Neon Tears', 'Hartzmann', 'hartzmann/neon-tears', '45UARE6EDTE85DS1', 'fete'),
  dreamflux: up('Dreamflux', 'Trinity', 'trinity/dreamflux', 'OUAYX4N8YTPVML0B', 'relais'),
  exotica: jn('Exotica', 'douce'),
  'la-course': jn('La Course', 'fete'),
  'love-got-you': up('Love Got You', 'Pecan Pie', 'pecan-pie/love-got-you', 'LFBFLMGG1PCBNKAN', 'relais'),
  'en-croisiere': jn('En Croisière', 'relais'),
  'show-your-moves': km('Show Your Moves', 'USUAN1100751', 'intro'),
  'happy-bee-surf': km('Happy Bee - Surf', 'USUAN1300015', 'chill'),
  motivator: km('Motivator', 'USUAN1100803', 'epique'),
  'raving-energy-faster': km('Raving Energy (faster)', 'USUAN1900012', 'intro'),
  'montauk-point': km('Montauk Point', 'USUAN1400013', 'intro'),
  'disco-con-tutti': km('Disco con Tutti', 'USUAN1200091', 'chill'),
  realizer: km('Realizer', 'USUAN1900024', 'epique'),
  'bit-shift': km('Bit Shift', 'USUAN1600045', 'intro'),
  nonstop: km('Nonstop', 'USUAN1600042', 'epique'),
};

const PLAYLISTS = {
  member: {
    intro: ['show-your-moves'], chill: ['happy-bee-surf'], douce: ['funkorama', 'getting-it-done'],
    epique: ['sunglasses', 'motivator'], fete: ['sambarama'], relais: ['love-got-you', 'sweat-time'],
  },
  server: {
    intro: ['bit-shift'], chill: ['after-party', 'voxel-revolution'], epique: ['walking-shoes', 'pamgaea'],
    douce: ['funkula', 'go-to-the-picnic'], fete: ['fade'], relais: ['en-croisiere', 'nonstop'],
  },
  global: { intro: ['montauk-point'], epique: ['rollin-at-5'], fete: ['neon-tears'], relais: ['so-alive', 'dreamflux'] },
  staff: {
    chill: ['disco-con-tutti', 'feels-good'], epique: ['summer-pride', 'realizer'], douce: ['exotica'],
    fete: ['la-course'], relais: ['dance-robot'],
  },
  trailer: { intro: ['raving-energy-faster'] },
  small: { douce: ['hug-convoy'], relais: ['sweet-sun'] },
};

export function listeningPlan(route, moods, playlists = PLAYLISTS) {
  const pool = {};
  for (const [mood, list] of Object.entries(playlists[route] ?? {})) pool[mood] = [...(list ?? [])];
  const segment = [];
  const tracks = [];
  let last = null;
  for (const mood of moods) {
    if (mood !== last) {
      const queue = pool[mood] ?? [];
      tracks.push(queue.length ? (queue.shift()) : null);
      last = mood;
    }
    segment.push(tracks.length - 1);
  }
  const spare = [...(pool.relais ?? []), ...Object.entries(pool).filter(([mood]) => mood !== 'relais').flatMap(([, list]) => list)];
  return { segment, tracks, spare };
}

export function creditsOf(route, playlists = PLAYLISTS) {
  return Object.entries(playlists[route] ?? {}).flatMap(([mood, list]) =>
    (list ?? []).map((slug) => ({ slug, mood: mood, track: TRACKS[slug] })),
  );
}

const VOLUME_KEY = 'kotbo.wrapped.volume';
const between = (value) => Math.max(0, Math.min(1, value));

/** Plays one track at a time, the next one fading in over the last. */
export class WrappedAudio {
  #context = null;
  #master = null;
  #entries = {};
  #current = null;
  #isReady = false;
  isEnabled = true;
  volume = 1;
  /** Gives the track after `slug` once it is over. */
  onEnded = null;

  constructor() {
    const saved = localStorage.getItem(VOLUME_KEY);
    if (saved !== null && Number.isFinite(Number(saved))) this.volume = between(Number(saved));
  }

  /** From a click only: browsers keep a page silent until then. */
  init() {
    if (this.#isReady) return;
    this.#isReady = true;
    try {
      this.#context = new AudioContext();
      this.#master = this.#context.createGain();
      this.#master.gain.value = this.isEnabled ? this.volume : 0;
      this.#master.connect(this.#context.destination);
      if (this.#context.state === 'suspended') this.#context.resume().catch(() => {});
    } catch {
      this.#context = null;
    }
  }

  #entryOf(slug) {
    if (this.#entries[slug]) return this.#entries[slug];
    const player = new Audio();
    player.preload = 'auto';
    player.src = `/wrapped-audio/${slug}.mp3`;
    let gain = null;
    if (this.#context) {
      try {
        const source = this.#context.createMediaElementSource(player);
        gain = this.#context.createGain();
        gain.gain.value = 0;
        source.connect(gain);
        gain.connect(this.#master);
      } catch {
        gain = null;
      }
    }
    if (!gain) player.volume = 0;
    player.muted = !this.isEnabled;
    player.addEventListener('ended', () => this.#ended(slug));
    this.#entries[slug] = { player, gain, volume: 0 };
    return this.#entries[slug];
  }

  #fade(entry, to, seconds) {
    entry.volume = to;
    clearTimeout(entry.timer);
    if (to === 0) entry.timer = setTimeout(() => { if (!entry.volume) entry.player.pause(); }, seconds * 1000 + 150);
    if (entry.gain) {
      const now = this.#context.currentTime;
      entry.gain.gain.cancelScheduledValues(now);
      entry.gain.gain.setValueAtTime(entry.gain.gain.value, now);
      entry.gain.gain.linearRampToValueAtTime(to, now + seconds);
      return;
    }
    const from = entry.player.volume;
    const start = performance.now();
    const step = (now) => {
      const part = Math.min(1, (now - start) / (seconds * 1000));
      entry.player.volume = between(from + (to * this.volume - from) * part);
      if (part < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }

  play(slug) {
    if (!this.#isReady || slug === this.#current) return;
    for (const [name, entry] of Object.entries(this.#entries)) if (name !== slug && entry.volume) this.#fade(entry, 0, 1.2);
    this.#current = slug;
    if (!slug) return;
    const entry = this.#entryOf(slug);
    entry.player.play().catch(() => {});
    this.#fade(entry, 0.8, 0.5);
  }

  preload(slug) {
    if (this.#isReady && slug) this.#entryOf(slug);
  }

  #ended(slug) {
    if (slug !== this.#current) return;
    this.#entries[slug].volume = 0;
    this.#current = null;
    const next = this.onEnded?.(slug);
    if (next) this.play(next);
  }

  dispose() {
    for (const entry of Object.values(this.#entries)) {
      clearTimeout(entry.timer);
      entry.player.pause();
      entry.player.removeAttribute('src');
    }
    this.#entries = {};
    this.#current = null;
    this.#context?.close().catch(() => {});
    this.#context = null;
    this.#isReady = false;
  }

  setVolume(value) {
    this.volume = between(value);
    localStorage.setItem(VOLUME_KEY, String(this.volume));
    if (this.#master) this.#master.gain.value = this.isEnabled ? this.volume : 0;
    for (const entry of Object.values(this.#entries)) if (!entry.gain && entry.volume) entry.player.volume = between(entry.volume * this.volume);
  }

  setEnabled(isEnabled) {
    this.isEnabled = isEnabled;
    if (this.#master) this.#master.gain.value = isEnabled ? this.volume : 0;
    for (const entry of Object.values(this.#entries)) entry.player.muted = !isEnabled;
  }
}

/**
 * The control of `audio`, put in `holder`: a button to mute it and a slider.
 * Gives back what the button does, for the keyboard.
 */
export function controlSound(holder, audio) {
  const control = copyOf('sound');
  const button = control.querySelector('button');
  const slider = control.querySelector('input');
  const show = () => {
    const level = audio.isEnabled ? audio.volume : 0;
    button.setAttribute('aria-pressed', String(level > 0));
    button.setAttribute('aria-label', told(audio.isEnabled ? 'wr_sound_off' : 'wr_sound_on'));
    control.dataset.level = level === 0 ? 'none' : level > 0.5 ? 'loud' : 'low';
    slider.value = level;
    slider.style.setProperty('--p', `${level * 100}%`);
  };
  const toggle = () => {
    audio.setEnabled(!audio.isEnabled);
    show();
  };
  button.addEventListener('click', toggle);
  slider.addEventListener('input', () => {
    const level = Number(slider.value);
    audio.setVolume(level);
    if (level > 0 && !audio.isEnabled) audio.setEnabled(true);
    show();
  });
  show();
  holder.replaceWith(control);
  return toggle;
}
