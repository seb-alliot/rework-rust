// Who voted for a suggestion and against it, asked when the dialog opens.
const dialog = document.getElementById('suggestion-voters');
const part = (name) => dialog.querySelector(`[data-part="${name}"]`);
const [note, lists] = [part('note'), part('lists')];
let turn = 0;

const made = (tag, text) => Object.assign(document.createElement(tag), { textContent: text });

function rowOf({ userId, name, avatarUrl }) {
  const shown = name || userId;
  const { files } = dialog.dataset;
  const row = document.createElement('li');
  const who = files ? Object.assign(document.createElement('a'), { href: files.replace('{user}', userId) }) : document.createElement('span');
  const avatar = avatarUrl ? Object.assign(new Image(), { crossOrigin: 'anonymous', alt: '', src: avatarUrl }) : made('i', shown[0].toUpperCase());
  who.append(avatar, made('b', shown));
  row.append(who);
  return row;
}

document.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-shows-voters]');
  if (!button) return;
  const now = ++turn;
  part('of').textContent = button.dataset.of;
  note.textContent = note.dataset.loading;
  note.hidden = false;
  lists.hidden = true;
  dialog.showModal();
  const voters = await fetch(button.dataset.showsVoters).then((response) => (response.ok ? response.json() : null)).catch(() => null);
  if (now !== turn) return;
  if (!voters) {
    note.textContent = note.dataset.failed;
    return;
  }
  for (const side of ['up', 'down']) {
    dialog.querySelector(`[data-count="${side}"]`).textContent = voters[side].length;
    const none = Object.assign(made('li', lists.dataset.none), { className: 'field__hint' });
    dialog.querySelector(`[data-voters="${side}"]`).replaceChildren(...(voters[side].length ? voters[side].map(rowOf) : [none]));
  }
  note.hidden = true;
  lists.hidden = false;
});
