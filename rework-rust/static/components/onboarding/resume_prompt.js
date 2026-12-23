// The question asked to who comes back to a setup left midway (`resume_prompt.html`).
import { send } from 'kotbo/send';
import { setup, wizard } from 'kotbo/onboarding-wizard';

const AWAY = 6 * 60 * 60 * 1000;
const KEY = `kotbo:onboarding:last-active:${setup.guildId}`;
/** At the start there is nothing to come back to, at the end nothing left to do. */
const NEVER_ON = ['kind', 'tracks', 'checkout'];

const prompt = document.querySelector('[data-resume-prompt]');

function lastActive() {
  try {
    return Number(localStorage.getItem(KEY)) || null;
  } catch {
    return null;
  }
}

function touch() {
  try {
    localStorage.setItem(KEY, String(Date.now()));
  } catch {
    // Without storage, the question is never asked.
  }
}

const last = lastActive();
prompt.hidden = last === null || Date.now() - last <= AWAY || NEVER_ON.includes(wizard.step);
touch();

// Each screen gone through counts as being there.
let { step } = wizard;
wizard.follow(() => {
  if (wizard.step === step) return;
  step = wizard.step;
  touch();
});

prompt.addEventListener('click', ({ target }) => {
  const answer = target.closest('[data-answer]')?.dataset.answer;
  if (!answer) return;
  prompt.hidden = true;
  const entry = {
    guildId: setup.guildId, page: '/', tab: '', feature: '', event: 'micro_feedback', dimension: `onboarding_resume:${answer}`, count: 1, valueSum: 0,
  };
  // What is lost of the telemetry is never told.
  send('POST', '/api/dashboard/telemetry', { entries: [entry] }).catch(() => null);
});
