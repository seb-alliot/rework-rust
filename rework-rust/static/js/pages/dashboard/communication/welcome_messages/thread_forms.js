// The three forms of the welcome thread: a hex code beside each color, how many
// rows a list holds, who says a message that names nobody, and the roles that
// replace one another. The forms are drawn again as they are saved: they are
// looked for each time.
const byId = (name) => document.getElementById(`welcome-thread-${name}`);
const rowsOf = (form) => [...form.querySelectorAll('[data-row]')];

// A color and its code hold the same value.
document.addEventListener('input', ({ target }) => {
  const color = target.closest('#welcome-thread [data-color]');
  if (!color) return;
  const [pick, code] = color.querySelectorAll('input');
  if (target === pick) code.value = pick.value;
  else if (/^#[0-9a-f]{6}$/i.test(code.value)) pick.value = code.value;
});

function count(form) {
  const rows = rowsOf(form).length;
  form.querySelector('[data-counts-rows]').textContent = rows;
  form.querySelector('[data-shown-empty]').hidden = rows > 0;
}

// A message that names nobody is said by the usual sender.
function nameSenders() {
  const sender = byId('settings').elements.webhookName.value;
  for (const field of byId('steps').querySelectorAll('[data-says-sender]')) field.placeholder = sender || field.dataset.saysSender;
}
const groupOf = (name) => name.trim().replace(/\s+/g, ' ');
const keyOf = (group) => group.toLocaleLowerCase('fr-FR');

/** What a row of the menu holds, of the roles that replace one another. */
function read(row) {
  const field = (name) => row.querySelector(`[name$="_${name}"]`);
  const picked = (name) => row.querySelector(`[data-field="${name}"]:checked`)?.value;
  return {
    row,
    label: field('label').value.trim(),
    kind: picked('actionType'),
    isExclusive: picked('roleAction') === 'EXCLUSIVE',
    group: groupOf(field('roleGroup').value),
  };
}

function made(tag, className, text) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  element.textContent = text;
  return element;
}

/** Says, in each row whose role replaces others, which rows go with it. */
function showGroups() {
  const texts = JSON.parse(document.getElementById('welcome-thread').dataset.texts);
  const all = rowsOf(byId('pages')).map(read);
  for (const page of all) {
    if (!page.isExclusive) continue;
    const part = (name) => page.row.querySelector(`[data-part="${name}"]`);
    const others = new Map(all.filter((other) => other !== page && other.isExclusive && other.group).map(({ group }) => [keyOf(group), group]));
    const names = [...others.values()].sort((a, b) => a.localeCompare(b, 'fr'));
    part('groups').replaceChildren(...names.map((name) => Object.assign(document.createElement('option'), { value: name })));
    const members = page.group ? all.filter((other) => other.kind === 'ROLE' && other.isExclusive && keyOf(other.group) === keyOf(page.group)) : [];
    part('members').replaceChildren(...(members.length
      ? members.map((member) => made('b', '', member.label || texts.announcements_thread_nameless_page))
      : [made('i', '', texts.announcements_role_enter_group_name)]));
    const note = part('group-note');
    const isAlone = Boolean(page.group) && members.length < 2;
    note.hidden = !isAlone && members.length < 2;
    note.classList.toggle('is-warning', isAlone);
    note.textContent = isAlone ? texts.announcements_role_exclusive_warning : texts.announcements_role_exclusive_info;
  }
}

function follow() {
  if (!byId('settings')) return;
  nameSenders();
  showGroups();
  count(byId('steps'));
  count(byId('pages'));
}

for (const type of ['input', 'change']) {
  document.addEventListener(type, ({ target }) => {
    if (target.closest('#welcome-thread')) follow();
  });
}
// A form saved, a row added, or the tab opened.
document.addEventListener('kotbo:added', follow);
follow();
