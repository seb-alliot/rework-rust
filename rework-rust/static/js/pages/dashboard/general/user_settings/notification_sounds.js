// The sounds of the notifications, one by type, so that an information and a
// problem are told apart without looking: glass notes for an information,
// marimba for a success, wood for a warning, felt chords for an error. All of
// it is made by WebAudio: no file to serve.
//   document.dispatchEvent(new CustomEvent('kotbo:play-sound', { detail: { tone: 'INFO' } }))
// `detail.played` says whether it went out.

/** `[frequency ratio, relative gain]` of each partial. */
const GLASS = [[1, 1], [1.004, 0.45], [2, 0.18], [3.01, 0.07], [5.4, 0.025]];
const MARIMBA = [[1, 1], [3.93, 0.28], [9.2, 0.05]];
const WOOD = [[1, 1], [2.76, 0.2], [5.4, 0.06]];
const FELT = [[1, 1], [1.003, 0.35], [2, 0.22], [3, 0.06]];

/** `attack`: seconds to rise; `room`: the share sent to the reverberation;
 * a note starts `at` seconds in and fades in `decay`. */
const VOICES = {
  INFO: {
    partials: GLASS, volume: 0.12, attack: 0.012, room: 0.35,
    notes: [{ frequency: 659.25, at: 0, decay: 0.6 }, { frequency: 987.77, at: 0.13, decay: 1.1 }],
  },
  SUCCESS: {
    partials: MARIMBA, volume: 0.18, attack: 0.003, room: 0.25,
    notes: [{ frequency: 783.99, at: 0, decay: 0.35 }, { frequency: 1046.5, at: 0.09, decay: 0.35 }, { frequency: 1567.98, at: 0.18, decay: 0.8 }],
  },
  WARNING: {
    partials: WOOD, volume: 0.24, attack: 0.004, room: 0.18,
    notes: [{ frequency: 587.33, at: 0, decay: 0.22 }, { frequency: 587.33, at: 0.15, decay: 0.45 }],
  },
  ERROR: {
    partials: FELT, volume: 0.13, attack: 0.01, room: 0.3,
    notes: [
      { frequency: 392, at: 0, decay: 0.35 }, { frequency: 493.88, at: 0, decay: 0.35, gain: 0.6 },
      { frequency: 293.66, at: 0.18, decay: 0.85 }, { frequency: 349.23, at: 0.18, decay: 0.85, gain: 0.6 },
    ],
  },
};

const REVERB_SECONDS = 0.9;
const HIGHEST_HEARD = 16000;

let audio = null;
let impulse = null;

/** The "room": a stereo noise that dies out, computed once. */
function roomImpulse(context) {
  if (impulse) return impulse;
  const length = Math.floor(context.sampleRate * REVERB_SECONDS);
  impulse = context.createBuffer(2, length, context.sampleRate);
  for (let channel = 0; channel < 2; channel++) {
    const data = impulse.getChannelData(channel);
    for (let i = 0; i < length; i++) data[i] = (Math.random() * 2 - 1) * (1 - i / length) ** 3;
  }
  return impulse;
}

function audioContext() {
  const Context = window.AudioContext ?? window.webkitAudioContext;
  if (!Context) return null;
  if (!audio) {
    try {
      audio = new Context();
    } catch {
      return null;
    }
  }
  if (audio.state === 'suspended') audio.resume().catch(() => {});
  return audio;
}

/** Whether the sound of `tone` went out. */
function play(tone) {
  const context = audioContext();
  if (!context || context.state !== 'running') return false;
  const voice = VOICES[tone] ?? VOICES.INFO;
  const start = context.currentTime + 0.01;

  const master = context.createGain();
  master.gain.value = voice.volume;
  // Partials on top of each other may saturate: the compressor keeps it clean.
  const compressor = context.createDynamicsCompressor();
  master.connect(compressor).connect(context.destination);
  const reverb = context.createConvolver();
  reverb.buffer = roomImpulse(context);
  const wet = context.createGain();
  wet.gain.value = voice.room;
  master.connect(reverb).connect(wet).connect(compressor);

  let end = start;
  for (const note of voice.notes) {
    const noteStart = start + note.at;
    voice.partials.forEach(([ratio, level], index) => {
      const frequency = note.frequency * ratio;
      if (frequency > HIGHEST_HEARD) return;
      // The high partials die out sooner than the fundamental.
      const decay = note.decay / (1 + index * 0.9);
      const oscillator = context.createOscillator();
      const gain = context.createGain();
      oscillator.type = 'sine';
      oscillator.frequency.setValueAtTime(frequency, noteStart);
      gain.gain.setValueAtTime(0, noteStart);
      gain.gain.linearRampToValueAtTime(level * (note.gain ?? 1), noteStart + voice.attack);
      gain.gain.exponentialRampToValueAtTime(0.0001, noteStart + decay);
      oscillator.connect(gain).connect(master);
      oscillator.start(noteStart);
      oscillator.stop(noteStart + decay + 0.05);
      end = Math.max(end, noteStart + decay + 0.05);
    });
  }

  // Nothing is left alive once the sound is over.
  setTimeout(() => {
    for (const node of [master, reverb, wet, compressor]) node.disconnect();
  }, Math.ceil((end - context.currentTime + REVERB_SECONDS) * 1000) + 100);
  return true;
}

// A browser only plays a sound after a gesture on the page: the first one
// wakes the audio up, so that the very first sound isn't silent.
function unlock() {
  if (audioContext()?.state !== 'running') return;
  removeEventListener('pointerdown', unlock, true);
  removeEventListener('keydown', unlock, true);
}
addEventListener('pointerdown', unlock, true);
addEventListener('keydown', unlock, true);

document.addEventListener('kotbo:play-sound', ({ detail }) => {
  detail.played = play(detail.tone);
});
