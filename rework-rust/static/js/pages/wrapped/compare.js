// The member's Wrapped beside the one of a friend who gives its public link: the
// server only tells what the friend chose to share.
import { archetypeLabel, emojiHtml, html, number, putHtml, told } from 'kotbo/wrapped-texts';

const dialog = document.getElementById('wrapped-compare');
const form = dialog.querySelector('form');
const button = form.querySelector('[type="submit"]');
const error = form.querySelector('[data-compare-error]');
const table = form.querySelector('table');
let mine = null;

const dataOf = ({ slides }, id) => slides.find((slide) => slide.id === id)?.data;
const ROWS = [
  ['wr_tile_messages', (one) => { const messages = dataOf(one, 'messages'); return messages && number(messages.total); }],
  ['wr_tile_voice', (one) => { const voice = dataOf(one, 'voice'); return voice && `${number(Math.round(voice.hours))} h`; }],
  ['wr_tile_streak', (one) => { const streak = dataOf(one, 'streak'); return streak && told('wr_days_short', { n: streak.longestDays }); }],
  ['wr_tile_peak', (one) => { const peak = dataOf(one, 'peak'); return peak && `${peak.peakHour} h`; }],
  ['wr_tile_emoji', (one) => dataOf(one, 'emojis')?.signature?.emoji],
  ['wr_tile_archetype', (one) => archetypeLabel(one.archetype.id)],
];

function fail(key) {
  error.textContent = told(key);
  error.hidden = false;
}

/** `snapshot`: the member's. */
export function openCompare(snapshot) {
  mine = snapshot;
  dialog.showModal();
}

form.addEventListener('submit', async (event) => {
  event.preventDefault();
  error.hidden = table.hidden = true;
  // The link, or its token alone.
  const token = form.elements.link.value.trim().match(/(?:\/w\/)?([A-Za-z0-9_-]{8,})\/?$/)?.[1];
  if (!token) {
    fail('wr_cmp_invalid');
    return;
  }
  button.disabled = true;
  try {
    const response = await fetch(`/api/public/wrapped/share/${encodeURIComponent(token)}`, { headers: { Accept: 'application/json' } });
    if (!response.ok) {
      fail(response.status === 404 ? 'wr_cmp_private' : 'wr_cmp_invalid');
      return;
    }
    const { snapshot: friend } = await response.json();
    table.querySelector('[data-friend]').textContent = friend.subject.displayName ?? '—';
    putHtml(table.tBodies[0], html`${ROWS.map(([label, read]) => html`<tr><td>${told(label)}</td><td>${emojiHtml(read(mine) ?? '—')}</td><td>${emojiHtml(read(friend) ?? '—')}</td></tr>`)}`);
    table.hidden = false;
  } catch {
    fail('wr_cmp_invalid');
  } finally {
    button.disabled = false;
  }
});
