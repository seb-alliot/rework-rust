// The dialogs of the members tab of `pages/dashboard/staff/_staff_management_content.html`:
// the member they are opened for, the grade their Discord roles give, the grades
// of a pole, the clearances added. Also in the file of a member, for its tab of the staff.
const PARTS = '#staff, #member-case';

/** What names its member to each dialog. */
const picks = new WeakMap();
document.addEventListener('click', ({ target }) => {
  const opener = target.closest('[data-opens]');
  const dialog = opener && document.getElementById(opener.dataset.opens);
  if (dialog) picks.get(dialog)?.(opener.closest('[data-member]'));
});

// Warned or blacklisted from their row or their file: the dialog names them.
function dressPreset(dialog) {
  const preset = dialog.querySelector('[data-preset]');
  const field = preset.nextElementSibling;
  const only = dialog.querySelector('[data-preset-only]');
  const picked = dialog.querySelector('[name="staffUserId"]');
  const pick = (holder) => {
    preset.hidden = !holder;
    field.hidden = !!holder;
    if (only) only.hidden = !holder;
    if (picked.localName === 'select') {
      picked.value = holder?.dataset.member ?? '';
      picked.dispatchEvent(new Event('change', { bubbles: true }));
    } else if (holder) {
      picked.value = holder.dataset.member;
      field.querySelector('input:not([type="hidden"])').value = holder.dataset.name;
    } else {
      field.querySelector('[data-member-search]').dispatchEvent(new Event('kotbo:clear'));
    }
    if (!holder) return;
    preset.querySelector('b').textContent = holder.dataset.name;
    preset.querySelector('small').textContent = holder.dataset.grade;
    const avatar = holder.querySelector('.user__avatar')?.cloneNode(true);
    preset.querySelector('[data-preset-avatar]').replaceChildren(...(avatar ? [avatar] : []));
  };
  picks.set(dialog, pick);
  preset.querySelector('button').addEventListener('click', () => {
    pick(null);
    field.querySelector('input:not([type="hidden"])').focus();
  });
}

function dressAdding(adding) {
  const grade = adding.elements.grade;
  const [usual, detected] = adding.querySelectorAll('#added-grade-usual span');
  const poles = [...adding.querySelectorAll('[data-other-poles] [data-pole]')];
  // The pole of the grade is no other pole.
  const follow = () => {
    const main = grade.selectedOptions[0]?.dataset.pole;
    for (const pole of poles) {
      const isMain = pole.dataset.pole === main;
      pole.hidden = isMain;
      if (isMain) pole.querySelector('select').value = '';
    }
    const others = adding.querySelector('[data-other-poles]');
    if (others) others.hidden = poles.every(({ hidden }) => hidden);
  };
  grade.addEventListener('change', follow);
  follow();
  adding.addEventListener('kotbo:picked', ({ detail: member }) => {
    adding.elements.username.value = member.username ?? '';
    adding.elements.avatarUrl.value = member.avatarUrl ?? '';
    const roles = member.roleIds ?? [];
    const found = [...grade.options].find(({ dataset }) => dataset.role && roles.includes(dataset.role));
    if (found) {
      grade.value = found.value;
      follow();
    }
    usual.hidden = !!found;
    detected.hidden = !found;
  });
}

// The grades of the pole picked, theirs first.
function dressPoles(poles) {
  const { hierarchyId: pole, grade } = poles.elements;
  const grades = [...grade.options].filter(({ value }) => value);
  const follow = (isPicked) => {
    for (const option of grades) {
      option.hidden = option.dataset.pole !== pole.value;
      option.disabled = option.hidden;
    }
    grade.disabled = !pole.value;
    if (isPicked) grade.value = pole.selectedOptions[0]?.dataset.grade ?? '';
  };
  pole.addEventListener('change', () => follow(true));
  follow(false);
}

// A level added in a pole is written in the list, saved with the others.
function dressAccess(adder) {
  const [pole, level] = adder.querySelectorAll('select');
  const button = adder.querySelector('button');
  const follow = () => { button.disabled = !pole.value || !level.value; };
  adder.addEventListener('change', follow);
  button.addEventListener('click', () => {
    const form = adder.closest('form');
    const access = form.querySelector(`[data-access="${CSS.escape(pole.value)}"]`);
    const chosen = access.querySelector('select');
    access.hidden = false;
    chosen.disabled = false;
    chosen.value = level.value;
    form.querySelector('[data-no-access]')?.remove();
    pole.selectedOptions[0].remove();
    pole.value = '';
    level.value = '';
    adder.hidden = pole.options.length < 2;
    follow();
  });
}

function dress(part) {
  part.querySelectorAll('#warn-member, #blacklist-member').forEach(dressPreset);
  part.querySelectorAll('#add-member form').forEach(dressAdding);
  part.querySelectorAll('#member-poles form').forEach(dressPoles);
  part.querySelectorAll('[data-adds-access]').forEach(dressAccess);
}
dress(document);
document.addEventListener('kotbo:added', ({ target }) => target.matches(PARTS) && dress(target));
