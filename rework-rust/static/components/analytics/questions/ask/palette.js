// The search itself: what is offered as a question is written, and its keys.
import { openPage } from 'kotbo/show';
import { el } from './elements.js';
import { searchViews, targetView } from '../words.js';
import { normalize } from '../words/spelling.js';

/**
 * `desk`: the questions `recent` and `pinned`. `ask(question, view)` opens a report;
 * `membersNamed` finds the members; `isReporting`: a report is open already.
 */
export function startPalette({ palette, desk, asked, t, signal, ask, membersNamed, fileOf, isReporting }) {
  const { views } = asked;
  const examples = ['anx_ask_ex_week', 'anx_ask_ex_daily', 'anx_ask_ex_top', 'anx_ask_ex_left'].map((key) => t(key));
  const input = palette.querySelector('[data-ask-input]');
  const list = palette.querySelector('[data-ask-rows]');
  const iconOf = (name) => palette.querySelector(`[data-ask-icon="${name}"]`).content.cloneNode(true);
  let rows = [];
  let selected = 0;
  let people = [];

  function rowsOf(text) {
    const row = (id, group, label, about, icon, run) => ({ id, group, label, about, icon, run });
    if (!text) {
      return [
        ...desk.pinned.map((question) => row(`pin-${question}`, t('anx_ask_pinned'), question, t('anx_ask_report'), 'star', () => ask(question))),
        ...desk.recent.filter((question) => !desk.pinned.includes(question)).map((question) => row(`recent-${question}`, t('anx_ask_recent'), question, t('anx_ask_report'), 'clock', () => ask(question))),
        ...examples.filter((example) => !desk.recent.includes(example) && !desk.pinned.includes(example)).map((example) => row(`ex-${example}`, t('anx_ask_examples'), example, t('anx_ask_report'), 'search', () => ask(example))),
      ];
    }
    const target = targetView(text, views);
    const view = views.find((each) => each.id === target);
    const report = row('report', t('anx_ask_report'), text, view ? `${view.section} · ${view.title}` : t('anx_ask_fallback'), 'bar-chart-2', () => ask(text));
    const others = searchViews(text, views).filter((each) => each.id !== target).map((each) => row(`view-${each.id}`, t('anx_ask_views'), each.title, each.section, 'trending-up', () => ask(text, each.id)));
    // What was asked or pinned before completes the sentence being typed.
    const wanted = normalize(text);
    const completions = [...new Set([...desk.pinned, ...desk.recent, ...examples])]
      .filter((question) => question !== text && normalize(question).includes(wanted))
      .slice(0, 3)
      .map((question) => row(`suggest-${question}`, t('anx_ask_suggestions'), question, t('anx_ask_report'), 'search', () => ask(question)));
    // A sentence not recognized: a member found comes before the overview.
    return view ? [report, ...completions, ...others] : [...people, report, ...completions, ...others];
  }

  function select(index) {
    selected = index;
    [...list.querySelectorAll('.ask-row')].forEach((button, at) => button.setAttribute('aria-selected', String(at === selected)));
  }

  function drawRows() {
    rows = rowsOf(input.value.trim());
    selected = Math.min(selected, Math.max(0, rows.length - 1));
    list.replaceChildren(...rows.flatMap((row, index) => {
      const button = el('button', 'ask-row', el('span', 'ask-row__icon', iconOf(row.icon)), el('span', 'ask-row__text', el('span', 'ask-row__label', row.label), el('span', 'ask-row__about', row.about)), el('kbd', 'ask-key', '↵'));
      button.type = 'button';
      button.setAttribute('aria-selected', String(index === selected));
      button.addEventListener('click', row.run);
      button.addEventListener('mouseenter', () => select(index));
      return row.group === rows[index - 1]?.group ? [button] : [el('p', 'ask-palette__group', row.group), button];
    }));
  }

  // A word that points at no view may be the name of a member.
  let searching = 0;
  function searchPeople() {
    const text = input.value.trim();
    clearTimeout(searching);
    people = [];
    // The name is searched as it was typed, uncorrected.
    const name = text.split(/\s+/).at(-1) ?? '';
    if (name.length < 3 || !asked.memberFile || targetView(text, views) !== null) return;
    searching = setTimeout(async () => {
      const members = await membersNamed(name, 4);
      if (input.value.trim() !== text || !palette.open) return;
      people = members.map((member) => ({ id: `member-${member.id}`, group: t('an_tab_members'), label: member.displayName, about: `@${member.username}`, icon: 'user', run: () => openPage(fileOf(member.id)) }));
      selected = 0;
      drawRows();
    }, 400);
  }

  function open() {
    input.value = '';
    selected = 0;
    people = [];
    drawRows();
    palette.showModal();
    input.focus();
  }

  input.addEventListener('input', () => {
    selected = 0;
    searchPeople();
    drawRows();
  });
  input.addEventListener('keydown', (event) => {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      if (rows.length) select((selected + (event.key === 'ArrowDown' ? 1 : rows.length - 1)) % rows.length);
      list.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
    } else if (event.key === 'Enter') {
      event.preventDefault();
      rows[selected]?.run();
    }
  });
  palette.addEventListener('click', (event) => {
    const box = palette.getBoundingClientRect();
    const isAround = event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom;
    if (event.target.closest('[data-ask-closes]') || (event.target === palette && isAround)) palette.close();
  });
  document.addEventListener('click', ({ target }) => {
    if (target.closest('[data-ask-opens]')) open();
  }, { signal });
  document.addEventListener('keydown', (event) => {
    if ((event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === 'j') {
      event.preventDefault();
      if (palette.open) palette.close();
      else if (!isReporting()) open();
    }
  }, { signal });

}
