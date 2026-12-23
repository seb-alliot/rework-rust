// `/admin/servers/{id}` (`pages/administration/server_sheet.html`): copies the id
// of the server, and says whom it shares with another one.
import { notices } from 'kotbo/notices';

/** The bot names no more of them. */
const MOST_NAMED = 200;

async function copy({ copiesId, copied }) {
  // Refused, the id is still written on the page.
  await navigator.clipboard.writeText(copiesId).then(() => notices.success(copied)).catch(() => null);
}

function line(template, { name, username, avatarUrl }) {
  const member = template.content.cloneNode(true);
  const image = member.querySelector('img');
  if (avatarUrl) image.src = avatarUrl;
  else image.remove();
  member.querySelector('b').textContent = name;
  member.querySelector('small').textContent = username ? `@${username}` : '';
  return member;
}

async function showShared(button) {
  const { readsShared, with: other } = button.dataset;
  const box = document.querySelector('[data-shared]');
  button.disabled = true;
  try {
    const response = await fetch(readsShared);
    const answer = await response.json().catch(() => null);
    if (!response.ok) throw Object.assign(new Error(`${readsShared}: ${response.status}`), { reason: answer?.error });
    const { members } = answer;
    const title = members.length >= MOST_NAMED ? box.dataset.titleFirst : box.dataset.title;
    const values = { name: other, n: members.length };
    box.querySelector('p').textContent = title.replace(/\{(name|n)\}/g, (_, key) => values[key]);
    const template = box.querySelector('template');
    box.querySelector('ul').replaceChildren(...members.map((member) => line(template, member)));
    box.hidden = false;
  } catch ({ reason }) {
    notices.error(reason ?? document.body.dataset.saveFailed);
  }
  button.disabled = false;
}

document.addEventListener('click', ({ target }) => {
  const copies = target.closest('[data-copies-id]');
  const shared = target.closest('[data-reads-shared]');
  if (copies) copy(copies.dataset);
  else if (shared) showShared(shared);
});
