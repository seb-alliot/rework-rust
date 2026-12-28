// The member a trial is played with: a field that searches the server's
// members as one types. `MemberSearchSelect.svelte`.
import { read } from 'kotbo/read';
import { el, icon, text } from './dom.js';

const WAIT_BEFORE_SEARCH = 300;
const MOST_FOUND = 15;

/**
 * `{node, disable(isDisabled)}`. `chosen` is the member already picked, shown
 * in the field; `onSelect(member)` is called with the one picked.
 */
export function memberSearch({ api, id, chosen = null, onSelect }) {
  let found = [];
  let highlighted = 0;
  let isLoading = false;
  let isOpen = false;
  let timer = null;
  let asked = 0;

  const nameOf = (member) => member.displayName || member.username;
  const input = el('input', {
    id,
    type: 'text',
    class: 'input input--sm',
    placeholder: text.wf_test_member_placeholder,
    autocomplete: 'off',
    value: chosen ? nameOf(chosen) : '',
  });
  const clear = el('button', { type: 'button', class: 'wf-replay-member__clear', 'aria-label': text.member_search_clear, hidden: !input.value }, icon('x', 14));
  const results = el('div', { class: 'wf-replay-member__results', hidden: true });
  const node = el('div', { class: 'wf-replay-member' }, input, clear, results);

  function quiet(words) {
    return el('p', { class: 'wf-replay-member__quiet' }, words);
  }

  function row(member, position) {
    const name = nameOf(member);
    const face = member.avatarUrl
      ? el('img', { class: 'wf-replay-member__face', src: member.avatarUrl, alt: '' })
      : el('span', { class: 'wf-replay-member__face' }, (name || '?').slice(0, 2));
    const button = el(
      'button',
      { type: 'button', class: `wf-replay-member__row${position === highlighted ? ' is-on' : ''}` },
      face,
      el(
        'span',
        { class: 'wf-replay-member__who' },
        el('span', { class: 'wf-replay-member__name' }, name),
        member.username && member.username !== member.displayName ? el('span', { class: 'wf-replay-member__handle' }, `@${member.username}`) : null,
      ),
      member.isOnServer ? null : el('span', { class: 'wf-replay-member__left' }, text.member_search_left_badge),
    );
    // On `mousedown`: the field would lose the focus and close the list before a click.
    button.addEventListener('mousedown', (event) => {
      event.preventDefault();
      select(member);
    });
    button.addEventListener('mouseenter', () => {
      highlighted = position;
      draw();
    });
    return button;
  }

  function draw() {
    clear.hidden = !input.value || input.disabled;
    results.hidden = !isOpen || input.disabled;
    if (results.hidden) return;
    const query = input.value.trim();
    if (isLoading) results.replaceChildren(quiet(text.member_search_loading));
    else if (!query) results.replaceChildren(quiet(text.member_search_prompt));
    else if (found.length === 0) results.replaceChildren(quiet(text.member_search_no_results));
    else results.replaceChildren(...found.map(row));
  }

  async function search(query) {
    const mine = ++asked;
    isLoading = true;
    draw();
    const params = new URLSearchParams({ q: query, limit: String(MOST_FOUND), botFilter: 'human' });
    let members = [];
    try {
      members = (await read(`${api}/members/search?${params}`))?.members ?? [];
    } catch {
      members = [];
    }
    // A slower answer to an older search is dropped.
    if (mine !== asked) return;
    found = members;
    highlighted = 0;
    isLoading = false;
    draw();
  }

  function select(member) {
    input.value = nameOf(member);
    isOpen = false;
    found = [];
    draw();
    onSelect(member);
  }

  input.addEventListener('input', () => {
    isOpen = true;
    clearTimeout(timer);
    const query = input.value.trim();
    if (!query) {
      asked += 1;
      found = [];
      isLoading = false;
    } else {
      timer = setTimeout(() => search(query), WAIT_BEFORE_SEARCH);
    }
    draw();
  });
  input.addEventListener('focus', () => {
    isOpen = true;
    draw();
  });
  input.addEventListener('blur', () => {
    isOpen = false;
    draw();
  });
  input.addEventListener('keydown', (event) => {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      isOpen = true;
      highlighted = Math.max(0, Math.min(highlighted + 1, found.length - 1));
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      highlighted = Math.max(highlighted - 1, 0);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      if (isOpen && found[highlighted]) select(found[highlighted]);
      return;
    } else if (event.key === 'Escape') {
      isOpen = false;
    } else {
      return;
    }
    draw();
  });
  clear.addEventListener('mousedown', (event) => {
    event.preventDefault();
    clearTimeout(timer);
    asked += 1;
    input.value = '';
    found = [];
    isLoading = false;
    draw();
  });

  return {
    node,
    disable(isDisabled) {
      input.disabled = isDisabled;
      draw();
    },
  };
}
