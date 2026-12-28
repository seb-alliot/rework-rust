// The words, numbers and elements of a Wrapped. `html` escapes what is put
// between its marks: a name chosen by a member is never read as HTML.
import { filled } from 'kotbo/public-look';
import { applyComputedStyles } from 'kotbo/styles';

/** The page they were read on, and they. */
let readOn;
let said = {};

function texts() {
  const page = document.querySelector('[data-wrapped]');
  if (page && page !== readOn) {
    readOn = page;
    said = JSON.parse(page.dataset.said ?? '{}');
  }
  return said;
}

/** The language numbers and dates are written in. */
const LOCALE = document.documentElement.lang === 'en' ? 'en-GB' : 'fr-FR';

export const isCalm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

/** The text `key`, each `{name}` replaced by its value; `undefined` when there is none. */
export const told = (key, values = {}) => (texts()[key] === undefined ? undefined : filled(said[key], values));

export const archetypeLabel = (id) => told(`wr_arch_${id}_label`) ?? id;
/** `isPublic`: told to someone else, where the phrase speaks to the member. */
export const archetypePhrase = (id, isPublic) => (isPublic ? told(`wr_arch_${id}_phrase_pub`) : undefined) ?? told(`wr_arch_${id}_phrase`) ?? '';
export const trendLabel = (trend) => told(`wr_s_cl_trend_${trend}`) ?? '';
export const emotionLabel = (key) => told(`wr_s_cl_emo_${key}`) ?? key;

// ---- Numbers and dates ----
const NUMBERS = new Intl.NumberFormat(LOCALE);
export const number = (value) => NUMBERS.format(value);

export function compact(value) {
  if (Math.abs(value) >= 10_000_000) return `${new Intl.NumberFormat(LOCALE, { maximumFractionDigits: 1 }).format(value / 1_000_000)} M`;
  return number(Math.round(value));
}

export function dayMonth(iso) {
  const date = new Date(iso.length === 10 ? `${iso}T12:00:00Z` : iso);
  return new Intl.DateTimeFormat(LOCALE, { day: 'numeric', month: 'long', timeZone: 'UTC' }).format(date);
}

/** `index`: 0 for Monday. */
export function weekdayName(index) {
  return new Intl.DateTimeFormat(LOCALE, { weekday: 'long', timeZone: 'UTC' }).format(new Date(Date.UTC(2026, 0, 5 + ((index % 7) + 7) % 7)));
}

export const monthName = (index, width = 'long') => new Intl.DateTimeFormat(LOCALE, { month: width, timeZone: 'UTC' }).format(new Date(Date.UTC(2026, index, 1)));

/** `4 min 30` below ten minutes. */
export function minutesLabel(minutes) {
  const whole = Math.floor(minutes);
  const seconds = Math.round((minutes - whole) * 60);
  return seconds > 0 && whole < 10 ? `${whole} min ${seconds}` : `${Math.round(minutes)} min`;
}

/** Between 11 pm and 4 am, in percent of the day. */
export function nightShare(hourly) {
  const total = hourly.reduce((a, b) => a + b, 0);
  if (!total) return 0;
  return Math.round(([23, 0, 1, 2, 3].reduce((sum, hour) => sum + (hourly[hour] ?? 0), 0) / total) * 100);
}

export const isCustomEmoji = (value) => /^\d{17,20}$/.test(value);
const initials = (name) => (name ?? '?').trim().slice(0, 1).toUpperCase() || '?';

// ---- Elements ----
class Markup {
  constructor(text) {
    this.text = text;
  }
}

const ESCAPED = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };

function written(value) {
  if (value instanceof Markup) return value.text;
  if (Array.isArray(value)) return value.map(written).join('');
  if (value === null || value === undefined || value === false) return '';
  return String(value).replace(/[&<>"']/g, (mark) => ESCAPED[mark]);
}

export const html = (parts, ...values) => new Markup(parts.reduce((text, part, i) => text + part + (i < values.length ? written(values[i]) : ''), ''));

/** Replaces what `holder` holds by `markup`, with its computed styles. */
export function putHtml(holder, markup) {
  holder.innerHTML = markup.text;
  applyComputedStyles(holder);
}

/** A copy of the page's part `name` (`<template data-wrapped-part>`). */
export const copyOf = (name) => document.querySelector(`[data-wrapped-part="${name}"]`).content.firstElementChild.cloneNode(true);

/** An emoji: the character, or its picture when it is a server's. */
export const emojiHtml = (value) => (isCustomEmoji(value)
  ? html`<img class="wr-emo" src="https://cdn.discordapp.com/emojis/${value}.webp?size=128" alt="emoji" crossorigin="anonymous">`
  : html`${value}`);

/** The picture of someone, or their initial. */
export const faceHtml = (person) => (person.avatarUrl
  ? html`<img src="${person.avatarUrl}" alt="" crossorigin="anonymous">`
  : html`<span class="av">${initials(person.displayName)}</span>`);
