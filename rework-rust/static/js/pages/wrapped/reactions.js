// The reactions to the slides of a server's Wrapped: six emojis with their count,
// the member's own marked. One counts at once, and is taken back when refused.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { told } from 'kotbo/wrapped-texts';

const USUAL = ['🔥', '😍', '😂', '😮', '👏', '💜'];
const NAMES = {
  '🔥': 'wr_react_fire', '😍': 'wr_react_love', '😂': 'wr_react_laugh',
  '😮': 'wr_react_wow', '👏': 'wr_react_applause', '💜': 'wr_react_heart',
};
const LOCALE = document.documentElement.lang === 'en' ? 'en-GB' : 'fr-FR';
const compactCount = (count) => (count >= 1000 ? `${new Intl.NumberFormat(LOCALE, { maximumFractionDigits: 1 }).format(count / 1000)} k` : String(count));

export class Reactions {
  /** By `slide|emoji`: how many, and whether the member is one of them. */
  #given = new Map();
  #emojis = USUAL;
  #isRead = false;
  #bars = new Set();

  constructor(guildId) {
    this.address = `/api/user/wrapped/guilds/${guildId}/reactions`;
    this.#load();
  }

  async #load() {
    const response = await fetch(this.address, { headers: { Accept: 'application/json' } }).catch(() => null);
    const read = response?.ok ? await response.json().catch(() => null) : null;
    // Without an answer there is no bar: one that does nothing would be worse.
    if (!read) return;
    if (read.emojis?.length) this.#emojis = read.emojis;
    for (const [slide, counts] of Object.entries(read.counts ?? {})) {
      for (const [emoji, count] of Object.entries(counts ?? {})) this.#of(slide, emoji).count = Math.max(0, Math.floor(Number(count) || 0));
    }
    for (const [slide, emojis] of Object.entries(read.mine ?? {})) {
      for (const emoji of emojis) this.#of(slide, emoji).isMine = true;
    }
    this.#isRead = true;
    for (const fill of this.#bars) fill();
  }

  #of(slide, emoji) {
    const key = `${slide}|${emoji}`;
    if (!this.#given.has(key)) this.#given.set(key, { count: 0, isMine: false, isBusy: false });
    return this.#given.get(key);
  }

  /** The bar of the slide `slide`, hidden until the reactions are read. */
  bar(slide, { isInline = false } = {}) {
    const bar = document.createElement('div');
    bar.className = 'wr-react';
    bar.classList.toggle('inline', isInline);
    bar.setAttribute('role', 'group');
    bar.setAttribute('aria-label', told('wr_react_group'));
    bar.hidden = true;
    const fill = () => {
      bar.hidden = false;
      bar.replaceChildren(...this.#emojis.map((emoji) => this.#button(slide, emoji)));
    };
    if (this.#isRead) fill();
    else this.#bars.add(fill);
    return bar;
  }

  #button(slide, emoji) {
    const button = document.createElement('button');
    const symbol = Object.assign(document.createElement('span'), { className: 'e', textContent: emoji });
    const counted = Object.assign(document.createElement('span'), { className: 'n' });
    for (const part of [symbol, counted]) part.setAttribute('aria-hidden', 'true');
    button.type = 'button';
    button.append(symbol, counted);
    const show = () => {
      const { count, isMine, isBusy } = this.#of(slide, emoji);
      button.setAttribute('aria-pressed', String(isMine));
      button.setAttribute('aria-label', told('wr_react_item', { name: told(NAMES[emoji] ?? '') ?? emoji, count }));
      button.disabled = isBusy;
      counted.hidden = count === 0;
      counted.textContent = compactCount(count);
    };
    button.addEventListener('click', () => this.#toggle(slide, emoji, show));
    show();
    return button;
  }

  async #toggle(slide, emoji, show) {
    const given = this.#of(slide, emoji);
    if (given.isBusy) return;
    const turn = () => {
      given.isMine = !given.isMine;
      given.count = Math.max(0, given.count + (given.isMine ? 1 : -1));
    };
    turn();
    given.isBusy = true;
    show();
    try {
      await send(given.isMine ? 'PUT' : 'DELETE', this.address, { slideId: slide, emoji });
    } catch {
      turn();
      notices.error(told('wr_react_error'));
    } finally {
      given.isBusy = false;
      show();
    }
  }
}
