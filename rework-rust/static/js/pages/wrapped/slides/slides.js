// The slides of a Wrapped: a member's, a server's, the ones of a server too
// small for one, those of all the member's servers, the staff's, and the trailer
// of Kotbo's year. A slide enters piece by
// piece, in the order of its `--d`.
import { compact, html, isCalm, number, putHtml, told } from 'kotbo/wrapped-texts';
import { LEAST, lead, sub, entering, actButton, hero } from './routes/pieces.js';
import { MEMBER } from './routes/member.js';
import { SERVER } from './routes/server.js';
import { GLOBAL } from './routes/global.js';
import { STAFF } from './routes/staff.js';
import { TRAILER } from './routes/trailer.js';

// ---- The only one of a server too small, or of a member without any other ----
const small = (info, { guildName }) => html`
  ${lead(told('wr_s_small_lead'))}
  ${hero(told('wr_s_small_hero'), { mode: 'w' })}
  ${info ? smallNumbers(info, guildName) : sub(told('wr_s_small_global'), 2)}
  ${entering(4, actButton('home', told('wr_back'), 'secondary'))}`;

const smallNumbers = (info, guildName) => html`
  ${sub(told('wr_s_small_desc', {
    guild: guildName,
    members: number(info.activeMembers),
    messages: number(info.messages),
    minMembers: number(info.minActiveMembers ?? LEAST.members),
    minMessages: number(info.minMessages ?? LEAST.messages),
  }), 2)}
  ${sub(told('wr_s_small_after'), 3)}`;

const ROUTES = { member: MEMBER, server: SERVER, global: GLOBAL, staff: STAFF, trailer: TRAILER };

// ---- On the page ----
/** Counts each number up from 0, slower and slower. */
function count(holder) {
  if (isCalm()) return;
  for (const counter of holder.querySelectorAll('[data-counts-to]')) {
    const target = Number(counter.dataset.countsTo);
    const start = performance.now() + 300;
    const step = (now) => {
      const part = Math.max(0, Math.min(1, (now - start) / 1300));
      counter.textContent = compact(Math.round(target * (1 - (1 - part) ** 3)));
      if (part < 1 && counter.isConnected) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }
}

/** One answer only; the channel is then told and the story goes on. */
function ask(holder, { top }, say, unlock) {
  const options = [...holder.querySelectorAll('[data-picks]')];
  const pick = (picked) => {
    for (const option of options) {
      const isRight = option.dataset.picks === top.channelId;
      option.disabled = true;
      option.classList.add(isRight ? 'ok' : 'no');
      if (!isRight && option !== picked) continue;
      const note = document.createElement('small');
      note.textContent = told(isRight ? 'wr_quiz_good' : 'wr_quiz_mine');
      option.append(note);
    }
    const isWon = picked.dataset.picks === top.channelId;
    const answer = holder.querySelector('[data-answer]');
    putHtml(answer, html`${hero(top.messages, { d: 0, mode: 'm' })}<p class="sub">${say('wr_m_quiz_reveal', { channel: top.name, pct: top.percent })} ${told(isWon ? 'wr_quiz_win' : 'wr_quiz_lose')}</p>`);
    count(answer);
    unlock();
  };
  for (const option of options) option.addEventListener('click', () => pick(option), { once: true });
}

/**
 * Fills `holder` with the slide `item` of `route`. `about`: `guild`, `subject`,
 * `since`, `small` and `isPublic`; `act(action)` answers its buttons, `unlock()` lets the
 * story go on after the question.
 */
export function showSlide(holder, { route, item, about, act, unlock }) {
  const name = about.subject?.displayName ?? '';
  const whole = {
    ...about,
    name,
    guildName: about.guild?.name ?? '',
    say: (key, values) => told(about.isPublic ? `${key}_pub` : key, values),
    who: name || told('wr_pub_someone'),
    whoMid: name || told('wr_pub_someone_mid'),
  };
  putHtml(holder, route === 'small' ? small(about.small, whole) : ROUTES[route][item.id](item.data, whole));
  count(holder);
  if (route === 'member' && item.id === 'favoriteChannel') ask(holder, item.data, whole.say, unlock);
  holder.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-act]');
    if (button) act(button.dataset.act);
  });
}
