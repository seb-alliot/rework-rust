// The dialogs of the members tab of `pages/dashboard/staff/staff_management.html`:
// the member they are opened for, the grade their Discord roles give, the grades
// of a pole, the clearances added.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

// Warned or blacklisted from their row or their file: the dialog names them.
for (const dialog of document.querySelectorAll('#warn-member, #blacklist-member')) {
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
  document.addEventListener('click', ({ target }) => {
    const opener = target.closest(`[data-opens="${dialog.id}"]`);
    if (opener) pick(opener.closest('[data-member]'));
  });
  preset.querySelector('button').addEventListener('click', () => {
    pick(null);
    field.querySelector('input:not([type="hidden"])').focus();
  });
}

const adding = document.querySelector('#add-member form');
if (adding) {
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
  // Then in the other poles, one by one: each one gives the member their roles.
  adding.addEventListener('kotbo:written', async (event) => {
    event.preventDefault();
    for (const button of adding.querySelectorAll('button')) button.disabled = true;
    const address = `${adding.dataset.members}/${adding.elements.userId.value}/hierarchy-grade`;
    try {
      for (const pole of poles.filter(({ hidden }) => !hidden)) {
        const chosen = pole.querySelector('select').value;
        if (chosen) await send('POST', address, { hierarchyId: pole.dataset.pole, grade: chosen });
      }
    } catch ({ reason }) {
      notices.error((typeof reason === 'string' && reason) || document.body.dataset.saveFailed);
    }
    location.reload();
  });
}

// The grades of the pole picked, theirs first.
const poles = document.querySelector('#member-poles form');
if (poles) {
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
for (const adder of document.querySelectorAll('[data-adds-access]')) {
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
