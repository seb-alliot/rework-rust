// `components/forms/member_search.html`: looks for a member as their name is
// written, and keeps the id of the one picked. A name without a pick is refused.
// With `data-takes-ids`, an id or a mention is taken as it is: they may have left.
// Sends `kotbo:picked` with what the bot said of them.
const PATIENCE = 300;
const MOST = 15;

const ID = /^(?:<@!?)?(\d{15,25})>?$/;

const made = (tag, className, text = '') => Object.assign(document.createElement(tag), { className, textContent: text });

function start(box) {
  const [input, value] = box.querySelectorAll('input');
  const clear = box.querySelector('button');
  const list = box.querySelector('ul');
  const { loading, none, prompt, left } = box.dataset;
  let members = [];
  let active = 0;
  let asked = 0;
  let timer;

  const isEmpty = () => !input.value.trim();

  function keep(id) {
    value.value = id;
    clear.hidden = isEmpty();
    input.setCustomValidity(id || isEmpty() ? '' : prompt);
    value.dispatchEvent(new Event('change', { bubbles: true }));
  }

  function open(rows) {
    list.replaceChildren(...rows);
    list.hidden = false;
    input.setAttribute('aria-expanded', 'true');
  }
  const say = (text) => open([made('li', 'member-search__note', text)]);

  function close() {
    list.hidden = true;
    input.setAttribute('aria-expanded', 'false');
    input.removeAttribute('aria-activedescendant');
  }

  function activate(at) {
    active = at;
    [...list.children].forEach((row, index) => row.setAttribute('aria-selected', String(index === at)));
    const row = list.children[at];
    if (!row) return;
    input.setAttribute('aria-activedescendant', row.id);
    row.scrollIntoView({ block: 'nearest' });
  }

  const tell = (member) => box.dispatchEvent(new CustomEvent('kotbo:picked', { bubbles: true, detail: member }));

  function rowOf(member, index) {
    const name = member.displayName || member.username || member.id;
    const row = made('li', 'member-search__member');
    row.id = `${list.id}-${index}`;
    row.setAttribute('role', 'option');
    const avatar = member.avatarUrl
      ? Object.assign(made('img', ''), { crossOrigin: 'anonymous', alt: '', src: member.avatarUrl })
      : made('i', '', name[0].toUpperCase());
    const text = made('span', '');
    text.append(made('b', '', name));
    if (member.username && member.username !== name) text.append(made('small', '', `@${member.username}`));
    row.append(avatar, text);
    if (member.isOnServer === false) row.append(made('em', '', left));
    return row;
  }

  async function search() {
    const query = new URLSearchParams({ q: input.value.trim(), limit: MOST, botFilter: 'human' });
    const turn = ++asked;
    say(loading);
    const answer = await fetch(`${box.dataset.asks ?? `/api/dashboard/guilds/${document.body.dataset.guild}/members/search`}?${query}`)
      .then((response) => (response.ok ? response.json() : null))
      .catch(() => null);
    // Another name was written, or the field was left.
    if (turn !== asked) return;
    members = answer?.members ?? [];
    if (!members.length) return say(none);
    open(members.map(rowOf));
    activate(0);
    // Their id was written.
    const named = members.find(({ id }) => id === value.value);
    if (named) tell(named);
  }

  function pick(member) {
    if (!member) return;
    input.value = member.displayName || member.username || member.id;
    keep(member.id);
    tell(member);
    close();
  }

  function stop() {
    clearTimeout(timer);
    asked += 1;
    members = [];
  }

  input.addEventListener('input', () => {
    stop();
    keep((box.dataset.takesIds !== undefined && input.value.trim().match(ID)?.[1]) || '');
    if (isEmpty()) return say(prompt);
    timer = setTimeout(search, PATIENCE);
  });
  input.addEventListener('focus', () => isEmpty() && say(prompt));
  input.addEventListener('blur', () => { stop(); close(); });
  input.addEventListener('keydown', (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && members.length) {
      event.preventDefault();
      activate((active + step + members.length) % members.length);
    } else if (event.key === 'Enter' && !value.value) {
      event.preventDefault();
      if (!list.hidden) pick(members[active]);
    } else if (event.key === 'Escape' && !list.hidden) {
      // The list only, not the dialog around it.
      event.preventDefault();
      event.stopPropagation();
      close();
    }
  });
  // Before the input loses the focus, which closes the list.
  list.addEventListener('mousedown', (event) => {
    event.preventDefault();
    pick(members[[...list.children].indexOf(event.target.closest('.member-search__member'))]);
  });
  clear.addEventListener('mousedown', (event) => event.preventDefault());
  clear.addEventListener('click', () => box.dispatchEvent(new Event('kotbo:clear')));
  box.addEventListener('kotbo:clear', () => {
    stop();
    input.value = '';
    keep('');
    close();
  });
}

const started = new WeakSet();
function startAll(within) {
  for (const box of within.querySelectorAll('[data-member-search]')) {
    if (started.has(box)) continue;
    started.add(box);
    start(box);
  }
}
startAll(document);
// A part drawn again by the server.
document.addEventListener('kotbo:added', ({ target }) => startAll(target));
