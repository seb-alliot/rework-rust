// The three forms of the welcome thread: a hex code beside each color, how many
// rows a list holds, the sequence and the menu checked before they leave, the
// address a choice of the menu opens, and the roles that replace one another.
import { notices } from 'kotbo/notices';

const whole = document.getElementById('welcome-thread');
const texts = JSON.parse(whole.dataset.texts);
const [settings, steps, pages] = ['settings', 'steps', 'pages'].map((name) => document.getElementById(`welcome-thread-${name}`));
const rowsOf = (form) => [...form.querySelectorAll('[data-row]')];

/** Stops a form that can't be saved as it is, and says why. */
function refuse(event, why) {
  event.preventDefault();
  event.stopPropagation();
  notices.error(why);
}

// A color and its code hold the same value.
whole.addEventListener('input', ({ target }) => {
  const color = target.closest('[data-color]');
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
  const sender = settings.elements.webhookName.value;
  for (const field of steps.querySelectorAll('[data-says-sender]')) field.placeholder = sender || field.dataset.saysSender;
}
settings.elements.webhookName.addEventListener('input', nameSenders);

steps.addEventListener('input', () => count(steps));
steps.addEventListener('kotbo:added', nameSenders);

// The field takes any number: it is brought back within what the bot accepts.
settings.addEventListener('submit', () => {
  const hours = settings.elements.inactivityDeleteHours;
  hours.value = Math.min(Number(hours.max), Math.max(Number(hours.min), Math.round(Number(hours.value) || Number(hours.dataset.usual))));
});

steps.addEventListener('submit', (event) => {
  if (rowsOf(steps).some((row) => !row.querySelector('[name="content"]').value.trim())) refuse(event, texts.announcements_thread_sequence_empty_content_error);
});

const groupOf = (name) => name.trim().replace(/\s+/g, ' ');
const keyOf = (group) => group.toLocaleLowerCase('fr-FR');

/** What a row of the menu holds. */
function read(row) {
  const field = (name) => row.querySelector(`[name="${name}"]`);
  const picked = (name) => row.querySelector(`[data-field="${name}"]:checked`)?.value;
  return {
    row,
    field,
    label: field('label').value.trim(),
    kind: picked('actionType'),
    roleId: field('roleId').value,
    isExclusive: picked('roleAction') === 'EXCLUSIVE',
    group: groupOf(field('roleGroup').value),
    link: picked('linkMode') === 'channel'
      ? (field('linkChannelId').value && pages.dataset.channelLink + field('linkChannelId').value)
      : field('linkAddress').value.trim(),
    hasEmbed: Boolean(field('embedTitle').value.trim() && field('embedDescription').value.trim()),
  };
}

function made(tag, className, text) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  element.textContent = text;
  return element;
}

/** Says, in each row whose role replaces others, which rows go with it. */
function showGroups(all) {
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
  const all = rowsOf(pages).map(read);
  for (const page of all) page.field('linkUrl').value = page.link;
  showGroups(all);
  count(pages);
}

pages.addEventListener('input', follow);
pages.addEventListener('change', follow);
// The list of a new row is named after it.
pages.addEventListener('kotbo:added', ({ target }) => {
  const list = target.querySelector('datalist');
  target.querySelector('[name="roleGroup"]').setAttribute('list', list.id);
  follow();
});
showGroups(rowsOf(pages).map(read));

/** What keeps the menu from being saved, if anything. */
function whatIsWrong(all) {
  const groups = new Map();
  for (const page of all) {
    if (!page.label) return texts.announcements_thread_page_missing_label_error;
    if (page.kind === 'EMBED' && !page.hasEmbed) return texts.announcements_thread_page_embed_missing_fields_error;
    if (page.kind === 'ROLE' && !page.roleId) return texts.announcements_thread_page_role_missing_error;
    if (page.kind === 'ROLE' && page.isExclusive) {
      if (!page.group) return texts.announcements_thread_page_exclusive_missing_group_error;
      const known = groups.get(keyOf(page.group)) ?? { name: page.group, roles: new Set() };
      known.roles.add(page.roleId);
      groups.set(keyOf(page.group), known);
    }
    if (page.kind === 'LINK' && !page.link) return texts.announcements_thread_page_link_missing_error;
  }
  const alone = [...groups.values()].find(({ roles }) => roles.size < 2);
  return alone && texts.announcements_thread_page_exclusive_min_roles_error.replace('{groupName}', alone.name);
}

pages.addEventListener('submit', (event) => {
  const wrong = whatIsWrong(rowsOf(pages).map(read));
  if (wrong) refuse(event, wrong);
});
