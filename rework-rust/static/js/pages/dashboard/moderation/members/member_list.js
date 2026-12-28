// The members picked in the list, kept from a page of it to the next: a role for all of
// them, two of them compared, or a file. And the address of the list, to share.
import { downloadCsv, downloadJson } from 'kotbo/csv';
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';

/** By id, what the file holds of each. */
const picked = new Map();
let isPicking = false;

/** The button of the page shown, and what it says while nothing is picked. */
let toggle;
let usual;
const bar = () => document.getElementById('member-selection');
const cards = () => document.querySelectorAll('#member-list [data-member]');

/** Shows what is picked, on the cards and in the bar. */
function follow() {
  toggle.setAttribute('aria-pressed', String(isPicking));
  toggle.querySelector('span').textContent = isPicking ? toggle.dataset.done : usual;
  document.getElementById('member-list').classList.toggle('is-picking', isPicking);
  for (const card of cards()) {
    if (isPicking) {
      card.setAttribute('role', 'button');
      card.setAttribute('aria-pressed', String(picked.has(JSON.parse(card.dataset.member).id)));
    } else {
      card.removeAttribute('role');
      card.removeAttribute('aria-pressed');
    }
  }

  const form = bar();
  form.hidden = !isPicking;
  for (const part of form.querySelectorAll('[data-when-picked]')) part.hidden = picked.size === 0;
  const count = form.querySelector('[data-count]');
  count.dataset.none ??= count.textContent;
  if (picked.size === 0) count.textContent = count.dataset.none;
  else count.textContent = picked.size === 1 ? count.dataset.one : count.dataset.many.replace('{count}', picked.size);
  form.elements.userIds.value = JSON.stringify([...picked.keys()]);
  const compares = form.querySelector('[data-compares]');
  compares.disabled = picked.size !== 2;
  compares.title = compares.disabled ? compares.dataset.needTwo : '';

  const { roleId } = form.elements;
  if (!roleId) return;
  const role = roleId.selectedOptions[0].textContent.replace(/^@/, '');
  for (const button of form.querySelectorAll('[data-question]')) {
    button.disabled = !roleId.value;
    button.dataset.confirms = button.dataset.question.replace('{role}', () => role).replace('{count}', picked.size);
  }
}

/** Whether there was still room for the member. */
function pick(card) {
  const member = JSON.parse(card.dataset.member);
  if (picked.has(member.id)) return true;
  if (picked.size >= Number(bar().dataset.most)) {
    notices.error(bar().dataset.tooMany);
    return false;
  }
  picked.set(member.id, member);
  return true;
}

function switchPicking() {
  isPicking = !isPicking;
  if (!isPicking) {
    picked.clear();
    if (bar().elements.roleId) bar().elements.roleId.value = '';
  }
  follow();
}

function exportPicked({ exportsPicked, columns }) {
  const members = [...picked.values()];
  const name = `kotbo_membres_selection_${new Date().toISOString().slice(0, 10)}`;
  if (exportsPicked === 'json') downloadJson(name, members);
  else downloadCsv(name, JSON.parse(columns), members.map(({ id, username, name: shown, joined, seen, messages }) => [id, username, shown, joined, seen, messages]));
}

async function copyView({ copiesView, copied }) {
  try {
    await navigator.clipboard.writeText(new URL(copiesView, location.origin).href);
    notices.success(copied);
  } catch {
    notices.error(document.body.dataset.saveFailed);
  }
}

// Before the link of a card is followed, by the browser or by htmx.
document.addEventListener('click', (event) => {
  const card = isPicking && event.target.closest('#member-list [data-member]');
  if (!card) return;
  event.preventDefault();
  event.stopPropagation();
  if (!picked.delete(JSON.parse(card.dataset.member).id)) pick(card);
  follow();
}, { capture: true });

// A button is pressed with the space bar too.
document.addEventListener('keydown', (event) => {
  if (event.key !== ' ' || !isPicking || !event.target.matches('#member-list [data-member]')) return;
  event.preventDefault();
  event.target.click();
});

document.addEventListener('click', ({ target }) => {
  const button = target.closest('button');
  if (!button) return;
  if (button.matches('[data-picks-page]')) {
    [...cards()].every(pick);
    follow();
  } else if (button.matches('[data-picks-none]')) {
    picked.clear();
    follow();
  } else if (button.matches('[data-exports-picked]')) exportPicked(button.dataset);
  else if (button.matches('[data-copies-view]')) copyView(button.dataset);
  else if (button.matches('[data-compares]')) {
    const waiting = document.getElementById('member-comparison-waiting').content.cloneNode(true);
    document.getElementById('member-comparison').replaceChildren(waiting);
  }
});

document.addEventListener('change', ({ target }) => {
  if (target.matches('#member-selection [name=roleId]')) follow();
});

document.addEventListener('kotbo:added', ({ target }) => {
  // As its page comes, it is followed below.
  if (!toggle?.isConnected) return;
  if (target.id === 'member-list' || target.querySelector?.('#member-list')) follow();
});

// The roles changed may take members out of a list filtered by role.
document.addEventListener('htmx:afterRequest', ({ detail: { elt, successful, requestConfig } }) => {
  if (successful && requestConfig.verb === 'post' && elt.id === 'member-selection') document.querySelector('.member-search').requestSubmit();
});

onPage('button[data-picks-members]', (button) => {
  toggle = button;
  usual = button.querySelector('span').textContent;
  picked.clear();
  isPicking = false;
  button.addEventListener('click', switchPicking);
  follow();
});
