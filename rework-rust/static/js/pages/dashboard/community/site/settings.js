// The settings of the site: the address is checked as it is typed and changing
// it is asked first, the automatic site is sent as the bot keeps it, and the
// site is only deleted once its address is typed.
import { asks } from 'kotbo/notices';
import { refusalOf } from './address.js';

const form = document.querySelector('[data-settings-form]');
const slug = form.elements.slug;
const { slug: savedSlug, baseUrl, slugQuestion, slugLabel } = form.dataset;
const isRefused = () => slug.value !== savedSlug && refusalOf(slug.value) !== null;

slug.addEventListener('input', () => {
  form.querySelector('[data-slug-hint]').textContent = baseUrl + slug.value;
  form.querySelector('[data-slug-hint]').hidden = isRefused();
  form.querySelector('[data-slug-error]').hidden = !isRefused();
  form.querySelector('[data-slug-note]').hidden = slug.value === savedSlug;
  slug.setAttribute('aria-invalid', String(isRefused()));
  document.querySelector('[data-saves-settings]').disabled = isRefused();
});

// Heard before the declared actions, which send the form.
let isSure = false;
form.addEventListener('submit', async (event) => {
  if (!isRefused() && (isSure || slug.value === savedSlug)) return;
  event.preventDefault();
  event.stopPropagation();
  if (isRefused()) return;
  const question = slugQuestion.replace('{old}', savedSlug).replace('{next}', slug.value);
  const { submitter } = event;
  isSure = await asks(question, { confirmLabel: slugLabel });
  if (isSure) form.requestSubmit(submitter);
  isSure = false;
});
form.addEventListener('kotbo:write', ({ detail }) => {
  for (const body of detail.bodies) {
    body.name = body.name.trim() || null;
    body.tagline = body.tagline.trim() || null;
  }
});

// ── Automatic site ──────────────────────────────────────────────────────────
const auto = document.querySelector('[data-auto-form]');
const USUAL_TAG = 'annonce';
const MOST_CHANNELS = 10;

for (const toggle of auto.querySelectorAll('[data-shows]')) {
  toggle.addEventListener('change', () => {
    for (const part of auto.querySelectorAll(`[data-shown-with="${toggle.dataset.shows}"]`)) part.hidden = !toggle.checked;
  });
}

/** A whole number between `least` and `most`: the bot's `int`. */
function within(value, least, most, usual) {
  const number = typeof value === 'number' ? value : NaN;
  return Number.isFinite(number) ? Math.min(most, Math.max(least, Math.round(number))) : usual;
}

// As `packages/shared` `normalizeSiteAuto`: the bot saves what it is sent.
auto.addEventListener('kotbo:write', ({ detail }) => {
  for (const { settings } of detail.bodies) {
    const { announcements, weeklySummary } = settings.auto;
    const tag = announcements.tag.trim().toLowerCase().replace(/[^a-z0-9à-ÿ-]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 30);
    announcements.tag = tag || USUAL_TAG;
    announcements.channelIds = [...new Set(announcements.channelIds ?? [])].slice(0, MOST_CHANNELS);
    announcements.minLength = within(announcements.minLength, 0, 2000, 80);
    weeklySummary.weekday = within(weeklySummary.weekday, 0, 6, 1);
    weeklySummary.hour = within(weeklySummary.hour, 0, 23, 9);
  }
});

// Nothing made: nothing to show again, and the edits stay.
auto.querySelector('[data-makes-module-pages]').addEventListener('kotbo:written', (event) => {
  if (!event.detail.answer?.created) event.preventDefault();
});

// ── Deleting the site ───────────────────────────────────────────────────────
const word = document.querySelector('[data-deletion-word]');
word.addEventListener('input', () => {
  document.querySelector('[data-deletes-site]').disabled = word.value !== word.dataset.deletionWord;
});
