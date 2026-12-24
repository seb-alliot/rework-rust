// The follow-up of a member by the cell. The bot traces each reading: the notes
// and the contents of a case are only asked on a click.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

async function start(panel) {
  if (!panel || panel.dataset.isDressed !== undefined) return;
  panel.dataset.isDressed = '';
  const { wellbeing: api, member, name } = panel.dataset;
  const said = JSON.parse(panel.dataset.said);
  const statuses = JSON.parse(panel.dataset.statuses);
  const part = (named) => panel.querySelector(`[data-part="${named}"]`);

  const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
  const written = (date) => new Date(date).toLocaleString(LANGUAGE, { day: '2-digit', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' });

  const element = (kind, text, properties = {}) => Object.assign(document.createElement(kind), { textContent: text }, properties);

  /** The cell only opens to a recent sign-in. */
  function asksToSignIn(code) {
    if (code !== 'WELLBEING_REAUTH') return false;
    part('reauth').hidden = false;
    if (part('profile')) part('profile').hidden = true;
    part('empty').hidden = true;
    return true;
  }

  /** `null` once the member has to sign in again; throws when it is refused. */
  async function read(path) {
    const answer = await fetch(`${api}${path}`);
    if (answer.ok) return answer.json();
    if (answer.status === 403 && asksToSignIn((await answer.json().catch(() => null))?.code)) return null;
    throw new Error(`${path}: ${answer.status}`);
  }

  /** Reads `path` while `button` waits, and gives the answer to `show`. */
  async function reveal(button, path, show) {
    button.disabled = true;
    try {
      const answer = await read(path);
      if (answer) show(answer);
    } catch {
      notices.error(said.failed);
    }
    button.disabled = false;
  }

  function noteOf({ authorName, createdAt, content, sensitive }) {
    const note = document.createElement('blockquote');
    const head = [sensitive && said.sensitive, authorName, written(createdAt)].filter(Boolean).join(' · ');
    note.append(element('small', head));
    if (sensitive) {
      const shows = element('button', said.shows, { type: 'button', className: 'btn btn-ghost btn-sm' });
      shows.addEventListener('click', () => shows.replaceWith(element('p', content)));
      note.append(shows);
    } else {
      note.append(element('p', content));
    }
    return note;
  }

  let notes = null;
  function drawNotes() {
    part('notes').replaceChildren(...(notes.length ? notes.map(noteOf) : [element('p', said.none)]));
  }

  part('reveals')?.addEventListener('click', ({ currentTarget }) => reveal(currentTarget, `/profiles/${member}`, ({ profile }) => {
    notes = profile?.notes ?? [];
    currentTarget.hidden = true;
    drawNotes();
  }));

  part('note')?.addEventListener('submit', async (event) => {
    event.preventDefault();
    const form = event.target;
    const content = form.elements.content.value.trim();
    if (!content) return;
    const submit = form.querySelector('[type="submit"]');
    submit.disabled = true;
    try {
      const answer = await send('POST', `${api}/profiles/${member}/notes`, { content, subjectName: name, sensitive: form.elements.sensitive.checked });
      if (notes) {
        notes.push(answer.note);
        drawNotes();
      }
      form.reset();
      notices.success(said.saved);
    } catch ({ reason, code }) {
      if (!asksToSignIn(code)) notices.error(reason || said.refused);
    }
    submit.disabled = false;
  });

  function caseOf({ id, title, createdAt, status }) {
    const item = document.createElement('li');
    const about = [written(createdAt), statuses[status] ?? status];
    const head = element('small', about.join(' · '));
    const button = element('button', said.reads, { type: 'button', className: 'btn btn-secondary btn-sm' });
    button.addEventListener('click', () => reveal(button, `/cases/${encodeURIComponent(id)}`, ({ item: content }) => {
      head.textContent = [content.createdByName, ...about].join(' · ');
      button.replaceWith(element('p', content.summary), ...(content.notes ?? []).map(noteOf));
    }));
    item.append(element('b', title), head, button);
    return item;
  }

  try {
    const answer = await read(`/cases?subjectUserId=${encodeURIComponent(member)}`);
    if (answer) {
      const cases = answer.cases ?? [];
      part('cases').replaceChildren(...cases.map(caseOf));
      part('empty').hidden = cases.length > 0;
    }
  } catch {
    // As a member without a case: the bot refuses who isn't in the cell.
    part('empty').hidden = false;
  }
}

start(document.querySelector('[data-wellbeing]'));
// In a window over the page.
document.addEventListener('kotbo:added', ({ target }) => start(target.querySelector('[data-wellbeing]')));
