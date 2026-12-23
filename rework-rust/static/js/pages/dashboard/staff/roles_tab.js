// The grades tab of `pages/dashboard/staff/staff_management.html`: a grade moved
// by its handle, with the mouse or the arrow keys; the dialogs of a grade, of a
// pole, of an import and of the clearance levels.
import { notices } from 'kotbo/notices';
import { moveGrade } from 'kotbo/staff-moves';

const plain = (text) => text.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase().trim();
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');

// ── Moving a grade ──
const tab = document.querySelector('.staff-roles');
if (tab) {
  const server = tab.dataset.server;
  // Every grade from the highest, as the bot orders them.
  const grades = JSON.parse(tab.dataset.order).map((grade) => ({ ...grade, pole: grade.pole ?? '' }));
  const saving = tab.querySelector('[data-saving]');
  let dragged = null;

  async function move(id, target) {
    try {
      const moved = await moveGrade(server, grades, id, target, () => {
        shown(id, target);
        saving.hidden = false;
      });
      if (!moved) return;
    } catch {
      notices.error(tab.dataset.failed);
    }
    location.reload();
  }

  /** The row where it goes, while it is saved. */
  function shown(id, target) {
    const row = tab.querySelector(`[data-grade="${id}"]`);
    const before = target.before && tab.querySelector(`[data-grade="${target.before}"]`);
    const list = before?.parentElement ?? tab.querySelector(`.staff-grade-list[data-pole="${target.pole}"]`);
    list?.querySelector('.staff-grade-list__empty')?.remove();
    list?.insertBefore(row, before || null);
  }

  const endDrag = () => {
    dragged = null;
    for (const over of tab.querySelectorAll('.is-over, .is-dragged')) over.classList.remove('is-over', 'is-dragged');
  };
  const poleOf = (list) => list.dataset.pole;

  for (const handle of tab.querySelectorAll('.staff-grade-row__handle')) {
    const row = handle.closest('[data-grade]');
    handle.addEventListener('dragstart', (event) => {
      dragged = row.dataset.grade;
      row.classList.add('is-dragged');
      event.dataTransfer.effectAllowed = 'move';
      event.dataTransfer.setData('text/plain', dragged);
      for (const empty of tab.querySelectorAll('.staff-grade-list__empty')) {
        empty.dataset.empty ??= empty.textContent;
        empty.textContent = empty.parentElement.dataset.dropText;
      }
    });
    handle.addEventListener('dragend', () => {
      endDrag();
      for (const empty of tab.querySelectorAll('.staff-grade-list__empty')) empty.textContent = empty.dataset.empty;
    });
    handle.addEventListener('keydown', (event) => {
      if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
      event.preventDefault();
      const grade = grades.find((each) => each.id === row.dataset.grade);
      const siblings = grades.filter((each) => each.pole === grade.pole);
      const index = siblings.indexOf(grade);
      if (event.key === 'ArrowUp' && index > 0) move(grade.id, { before: siblings[index - 1].id, pole: grade.pole });
      else if (event.key === 'ArrowDown' && index < siblings.length - 1) move(grade.id, { before: siblings[index + 2]?.id, pole: grade.pole });
    });
  }

  for (const row of tab.querySelectorAll('.staff-grade-row')) {
    row.addEventListener('dragover', (event) => {
      if (!dragged) return;
      event.preventDefault();
      event.stopPropagation();
      if (row.dataset.grade !== dragged) row.classList.add('is-over');
    });
    row.addEventListener('dragleave', () => row.classList.remove('is-over'));
    row.addEventListener('drop', (event) => {
      event.preventDefault();
      event.stopPropagation();
      const id = dragged;
      endDrag();
      if (id) move(id, { before: row.dataset.grade, pole: poleOf(row.parentElement) });
    });
  }

  for (const list of tab.querySelectorAll('.staff-grade-list')) {
    list.addEventListener('dragover', (event) => {
      if (!dragged) return;
      event.preventDefault();
      list.classList.add('is-over');
    });
    list.addEventListener('dragleave', (event) => {
      if (!list.contains(event.relatedTarget)) list.classList.remove('is-over');
    });
    list.addEventListener('drop', (event) => {
      event.preventDefault();
      const id = dragged;
      endDrag();
      if (id) move(id, { pole: poleOf(list) });
    });
  }

  // The settings of the staff, saved as they are picked.
  const settings = tab.querySelector('.staff-global__fields');
  const said = tab.querySelector('.staff-global__saving');
  settings?.addEventListener('kotbo:write', () => { said.textContent = settings.dataset.savingText; });
  settings?.addEventListener('kotbo:written', () => { said.textContent = ''; });
}

// ── A grade ──
const gradeForm = document.querySelector('[data-grade-form]');
if (gradeForm) {
  const isNew = gradeForm.dataset.isNew === 'true';
  const taken = JSON.parse(gradeForm.dataset.taken);
  const name = gradeForm.elements.name;
  const role = gradeForm.elements.discordRoleId;
  const roles = [...role.options].filter((option) => option.value).map((option) => ({ id: option.value, name: option.text }));
  const roleName = (id) => roles.find((each) => each.id === id)?.name ?? '';
  // A name already taken is refused.
  const check = () => {
    const same = isNew && taken.find((each) => plain(each) === plain(name.value));
    name.setCustomValidity(same ? filled(gradeForm.dataset.existsText, { name: same }) : '');
  };
  name.addEventListener('input', check);
  // A Discord role picked names the new grade.
  role.addEventListener('change', () => {
    if (!isNew) return;
    const picked = roleName(role.value);
    if (picked && (!name.value.trim() || roles.some((each) => each.name === name.value))) {
      name.value = picked;
      check();
    }
  });
  gradeForm.addEventListener('kotbo:write', ({ detail }) => {
    const [body] = detail.bodies;
    body.name = body.name.trim();
    if (!isNew) return;
    // The grade takes the name of its Discord role, or the role of its name.
    const linked = body.discordRoleId
      ? roles.find((each) => each.id === body.discordRoleId)
      : roles.find((each) => each.id === body.name || plain(each.name) === plain(body.name));
    if (linked) Object.assign(body, { name: linked.name, discordRoleId: linked.id });
  });
}

// ── A pole ──
const poleForm = document.querySelector('[data-pole-form]');
if (poleForm) {
  const { name, description, color, icon, poleRoleId } = poleForm.elements;
  const pick = poleForm.querySelector('[data-color-pick]');
  const separator = poleForm.elements.separatorStyle;
  const separatorRole = poleForm.querySelector('#pole-separator-role');
  const suggest = poleForm.querySelector('[data-suggests]');
  const preview = poleForm.querySelector('[data-preview]');
  const separatorName = {
    line: (n) => `──── ${n} ────`,
    heavy: (n) => `━━━ ${n} ━━━`,
    double: (n) => `══ ${n} ══`,
    brackets: (n) => `【 ${n} 】`,
    stars: (n) => `✦ ${n} ✦`,
    arrows: (n) => `» ${n} «`,
    rule: () => '────────────────',
  };
  const called = (style, pole) => separatorName[style](pole.trim().toUpperCase().slice(0, 60));

  function show() {
    const shown = name.value.trim() || '…';
    for (const option of separator.querySelectorAll('[data-separator]')) option.text = called(option.value, shown);
    poleRoleId.querySelector('[value="__create__"]').text = filled(poleForm.dataset.createsText, { name: shown });
    suggest.textContent = filled(poleForm.dataset.suggestText, { name: called(suggest.dataset.suggests, name.value) });
    suggest.hidden = !!separator.value || !name.value.trim();
    separatorRole.closest('[data-separator-role]').hidden = separator.value !== 'role';
    preview.querySelector('[data-preview-name]').textContent = name.value || poleForm.dataset.emptyName;
    preview.querySelector('[data-preview-description]').textContent = description.value || poleForm.dataset.emptyDescription;
  }
  function showIcon() {
    const drawn = preview.querySelector('.hierarchy-icon');
    const tint = /^#[\da-f]{6}$/i.test(color.value) ? color.value : 'var(--primary-color)';
    drawn.style.color = tint;
    drawn.style.background = `color-mix(in srgb, ${tint} 14%, transparent)`;
    if (!icon.value.trim()) return;
    const emoji = Object.assign(document.createElement('span'), { textContent: icon.value.trim() });
    emoji.style.fontSize = '20px';
    drawn.replaceChildren(emoji);
  }
  name.addEventListener('input', show);
  description.addEventListener('input', show);
  separator.addEventListener('change', show);
  suggest.addEventListener('click', () => {
    separator.value = suggest.dataset.suggests;
    show();
  });
  pick.addEventListener('input', () => {
    color.value = pick.value;
    showIcon();
  });
  color.addEventListener('input', () => {
    if (/^#[\da-f]{6}$/i.test(color.value)) pick.value = color.value;
    showIcon();
  });
  icon.addEventListener('input', showIcon);
  icon.addEventListener('change', showIcon);
  poleForm.addEventListener('kotbo:write', ({ detail }) => {
    const [body] = detail.bodies;
    const kind = separator.value;
    Object.assign(body, {
      name: body.name.trim(),
      description: body.description?.trim() || null,
      icon: body.icon?.trim() || null,
      poleRoleId: body.poleRoleId === '__create__' ? null : body.poleRoleId,
      createPoleRole: body.poleRoleId === '__create__',
      separatorStyle: kind && kind !== 'role' ? kind : null,
      // A style of Kotbo keeps the role made for it; otherwise the server makes one again.
      separatorRoleId: kind === 'role' ? separatorRole.value || null : kind ? poleForm.dataset.madeSeparator || null : null,
    });
  });
}

// ── An import: what it did is shown in the dialog ──
const importForm = document.querySelector('[data-import-form]');
importForm?.addEventListener('kotbo:written', (event) => {
  event.preventDefault();
  const { answer } = event.detail;
  for (const count of importForm.querySelectorAll('[data-count]')) count.textContent = answer?.[count.dataset.count] ?? 0;
  importForm.querySelector('[data-result]').hidden = false;
  importForm.querySelector('[data-asks]').hidden = true;
  importForm.querySelector('[type="submit"]').hidden = true;
  const close = importForm.querySelector('[data-done-label]');
  close.textContent = close.dataset.doneLabel;
  close.classList.replace('btn-ghost', 'btn-secondary');
});

// ── A clearance level: its rank is left to the bot when it is empty ──
document.querySelector('[data-level-form]')?.addEventListener('kotbo:write', ({ detail }) => {
  const [body] = detail.bodies;
  body.name = body.name.trim();
  if (body.rank === null) delete body.rank;
});
