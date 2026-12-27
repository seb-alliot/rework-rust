// The inbox of `components/tickets/inbox.html`. `live_parts.js` opens the tickets
// in place and reads the inbox again when the server says it changed; here, what
// stays in the browser: which column a phone shows, the field to answer, the
// search as it is typed, the tags, the keys, and the new messages of the opened
// ticket.
import { show } from 'kotbo/live-parts';
import { onPage } from 'kotbo/page';
import { applyComputedStyles } from 'kotbo/styles';

const SHELL = '#ticket-inbox';
/** Below it, one column: the list, the conversation and the infos are sheets. */
const NARROW = 640;
const SEARCH_WAIT = 300;
const FIELD_MAX = 132;

onPage('#ticket-inbox', (_, signal) => {
  const shell = () => document.querySelector(SHELL);
  let pane = shell()?.dataset.pane ?? 'list';
  let ticket = shell()?.dataset.ticket ?? '';

  // ── Columns ─────────────────────────────────────────────

  /** In a conversation on a phone, the tabs step aside: the screen is hers. */
  function immerse() {
    const root = shell();
    const isOn = Boolean(root) && root.clientWidth > 0 && root.clientWidth < NARROW && root.dataset.pane !== 'list';
    if (isOn && !('ticketsImmersive' in document.body.dataset)) root.scrollIntoView({ block: 'start' });
    document.body.toggleAttribute('data-tickets-immersive', isOn);
  }

  function setPane(next) {
    const root = shell();
    if (!root) return;
    pane = next;
    root.dataset.pane = next;
    immerse();
  }

  document.addEventListener('click', (event) => {
    const to = event.target.closest(`${SHELL} [data-pane-to]`);
    if (to) setPane(to.dataset.paneTo);
  }, { signal });

  const resizes = new ResizeObserver(immerse);
  resizes.observe(document.body);

  function scrollToBottom() {
    const log = document.getElementById('tk-messages');
    if (log) log.scrollTop = log.scrollHeight;
  }

  /** What is typed in the field, and the name it will be sent under. */
  let draft = '';
  let replyAs = '';
  document.addEventListener('htmx:beforeSwap', ({ detail }) => {
    if (detail.shouldSwap && detail.requestConfig.elt.matches('[data-composer]')) draft = '';
  }, { signal });

  // The inbox read again, alone or with the rest of the page: the same ticket keeps the
  // column it was in, and the answer being written.
  document.addEventListener('kotbo:replaced', ({ target }) => {
    const root = target.matches?.(SHELL) ? target : target.querySelector?.(SHELL);
    if (!root) return;
    const isSame = root.dataset.ticket === ticket;
    if (isSame) root.dataset.pane = pane;
    else draft = replyAs = '';
    // Drawn by a form of the page: the answer just sent is the last message.
    if (!isSame || root !== target) scrollToBottom();
    ticket = root.dataset.ticket;
    pane = root.dataset.pane;
    if (replyAs) root.querySelector(`[data-reply-as="${CSS.escape(replyAs)}"]`)?.click();
    const field = root.querySelector('[data-composer-field]');
    if (field) field.value = draft;
    prepare();
    immerse();
  }, { signal });

  // ── New messages ────────────────────────────────────────

  let reading = 0;
  document.addEventListener('kotbo:said', async ({ detail }) => {
    if (detail.type !== 'new_ticket_message' || !ticket || detail.ticketId !== ticket) return;
    const now = ++reading;
    try {
      const response = await fetch(location.href);
      if (!response.ok) return;
      const fresh = new DOMParser().parseFromString(await response.text(), 'text/html').getElementById('tk-messages');
      const log = document.getElementById('tk-messages');
      if (now !== reading || !fresh || !log || shell()?.dataset.ticket !== ticket) return;
      log.replaceChildren(...fresh.childNodes);
      applyComputedStyles(log);
      log.dispatchEvent(new Event('kotbo:replaced', { bubbles: true }));
      scrollToBottom();
    } catch {
      // The next message, or the next reading of the inbox, catches up.
    }
  }, { signal });

  // ── The field ───────────────────────────────────────────

  function fitField(field) {
    const form = field.form;
    draft = field.value;
    field.style.height = 'auto';
    field.style.height = `${Math.min(field.scrollHeight, FIELD_MAX)}px`;
    const isTyping = field.value.trim().length > 0;
    form.classList.toggle('composer--typing', isTyping);
    const send = form.querySelector('[data-composer-send]');
    send.disabled = !isTyping;
    const wrap = form.querySelector('[data-composer-reason]');
    if (wrap) wrap.title = isTyping ? '' : wrap.dataset.composerReason;
  }

  document.addEventListener('input', ({ target }) => {
    if (target.matches('[data-composer-field]')) fitField(target);
  }, { signal });

  document.addEventListener('keydown', (event) => {
    const field = event.target;
    if (!field.matches?.('[data-composer-field]') || event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
    event.preventDefault();
    if (field.value.trim()) field.form.requestSubmit();
  }, { signal });

  document.addEventListener('click', ({ target }) => {
    const choice = target.closest('[data-reply-as]');
    if (choice) {
      const form = shell()?.querySelector('[data-composer]');
      if (!form) return;
      const { name, avatar, initial, label } = choice.dataset;
      ({ replyAs } = choice.dataset);
      form.querySelector('[data-composer-profile]').value = replyAs;
      const picture = form.querySelector('[data-composer-avatar]');
      const letter = form.querySelector('[data-composer-initial]');
      picture.hidden = !avatar;
      if (avatar) picture.src = avatar;
      letter.hidden = Boolean(avatar);
      letter.textContent = initial;
      const shown = form.querySelector('[data-composer-name]');
      shown.textContent = name;
      shown.classList.toggle('composer__name--team', Boolean(replyAs));
      form.querySelector('[data-composer-who]').setAttribute('aria-label', label);
      for (const each of choice.parentElement.querySelectorAll('[data-reply-as]')) {
        each.setAttribute('aria-checked', String(each === choice));
      }
      return;
    }
    const macro = target.closest('[data-macro]');
    if (macro) {
      const field = shell()?.querySelector('[data-composer-field]');
      if (!field) return;
      const content = macro.dataset.macro;
      field.value = field.value.trim() ? `${field.value.trimEnd()}\n${content}` : content;
      macro.closest('[popover]')?.hidePopover();
      fitField(field);
      field.focus();
    }
  }, { signal });

  // ── The search ──────────────────────────────────────────

  let searchTimer;
  const searchForm = () => shell()?.querySelector('[data-inbox-search]');

  document.addEventListener('input', ({ target }) => {
    if (!target.matches('#inbox-search')) return;
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => target.form.requestSubmit(), SEARCH_WAIT);
  }, { signal });

  function clearSearch() {
    const form = searchForm();
    if (!form) return;
    clearTimeout(searchTimer);
    form.elements.q.value = '';
    form.requestSubmit();
  }

  document.addEventListener('click', ({ target }) => {
    if (target.closest('[data-inbox-clear]')) clearSearch();
  }, { signal });

  document.addEventListener('keydown', (event) => {
    if (!event.target.matches?.('#inbox-search')) return;
    if (event.key === 'Escape' && event.target.value) {
      event.preventDefault();
      clearSearch();
    } else if (event.key === 'Enter' && event.target.form.dataset.first) {
      // Enter opens the first ticket found.
      event.preventDefault();
      clearTimeout(searchTimer);
      show(event.target.form.dataset.first);
    }
  }, { signal });

  // ── Keys ────────────────────────────────────────────────

  const isMac = /Mac|iPhone|iPad/.test(navigator.platform);

  /** Ctrl or Cmd + F, and `/`, go to the search; `j` / `k` (and Alt + arrows) through the list. */
  document.addEventListener('keydown', (event) => {
    const search = document.getElementById('inbox-search');
    if (!search) return;
    const target = event.target;
    const isTyping = target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);
    if ((event.key === 'f' && (event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey) || (event.key === '/' && !isTyping)) {
      event.preventDefault();
      search.focus();
      search.select();
      return;
    }
    if (isTyping || event.ctrlKey || event.metaKey) return;
    const down = event.key === 'j' || (event.altKey && event.key === 'ArrowDown');
    const up = event.key === 'k' || (event.altKey && event.key === 'ArrowUp');
    if (!down && !up) return;
    const rows = [...shell().querySelectorAll('.inbox-row[href]')];
    if (!rows.length) return;
    event.preventDefault();
    const index = rows.findIndex((row) => row.classList.contains('inbox-row--active'));
    const next = index === -1 ? 0 : Math.min(rows.length - 1, Math.max(0, index + (down ? 1 : -1)));
    rows[next].scrollIntoView({ block: 'nearest' });
    rows[next].click();
  }, { signal });

  // ── Tags ────────────────────────────────────────────────

  function saveTags(form, tags) {
    form.querySelector('[data-tags-value]').value = JSON.stringify(tags);
    form.requestSubmit();
  }

  const tagsOf = (form) => JSON.parse(form.querySelector('[data-tags-value]').value || '[]');

  function addTag(input) {
    const tag = input.value.trim().toLowerCase().replace(/\s+/g, '-');
    input.value = '';
    const form = input.closest('[data-tags]');
    const tags = tagsOf(form);
    if (!tag || tags.includes(tag)) return;
    saveTags(form, [...tags, tag]);
  }

  document.addEventListener('keydown', (event) => {
    const input = event.target;
    if (!input.matches?.('[data-tag-input]')) return;
    if (event.key === 'Enter' || event.key === ',') {
      event.preventDefault();
      addTag(input);
    } else if (event.key === 'Backspace' && !input.value) {
      const form = input.closest('[data-tags]');
      const tags = tagsOf(form);
      if (tags.length) saveTags(form, tags.slice(0, -1));
    }
  }, { signal });

  document.addEventListener('focusout', ({ target }) => {
    if (target.matches?.('[data-tag-input]') && target.value.trim()) addTag(target);
  }, { signal });

  // ── The description ─────────────────────────────────────

  document.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-unfolds]');
    if (!button) return;
    const text = document.getElementById(button.getAttribute('aria-controls'));
    const isOpen = button.getAttribute('aria-expanded') !== 'true';
    text.classList.toggle('tk-facts__description--folded', !isOpen);
    button.setAttribute('aria-expanded', String(isOpen));
    button.textContent = isOpen ? button.dataset.lessText : button.dataset.moreText;
  }, { signal });

  // ── Each time the inbox is drawn ────────────────────────

  function prepare() {
    if (isMac) {
      for (const key of document.querySelectorAll(`${SHELL} .inbox-search__kbd`)) key.textContent = '⌘ F';
    }
    const field = shell()?.querySelector('[data-composer-field]');
    if (field) fitField(field);
  }

  prepare();
  immerse();
  scrollToBottom();
  signal.addEventListener('abort', () => {
    resizes.disconnect();
    clearTimeout(searchTimer);
    reading += 1;
    document.body.removeAttribute('data-tickets-immersive');
  }, { once: true });
});
