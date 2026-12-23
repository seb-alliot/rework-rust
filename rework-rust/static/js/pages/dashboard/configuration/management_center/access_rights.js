// The rights of the roles and the MCP keys, in `form[data-rights]`: one row for a
// holder in a section. The bot keeps the rules of a section as a whole, so each
// section that changed is written with all its rules, those the page doesn't
// show included.
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const boxesOf = (row) => [...row.querySelectorAll('[data-right]')];
const rowsOf = (form) => [...form.querySelectorAll('[data-feature]')];
const forms = [...document.querySelectorAll('form[data-rights]')];
const saved = new Map(forms.map((form) => [form, JSON.parse(form.dataset.rules)]));
let isLeaving = false;

/** The rule of a row; none isn't the same as one that grants nothing. */
function ruleOf(row, holder) {
  if (row.dataset.hasRule === undefined) return null;
  const rights = boxesOf(row).map((box) => [box.dataset.right, box.checked]);
  return { [holder]: row.dataset.who, ...Object.fromEntries(rights) };
}

/** The rules of each section as the form shows them. */
function rulesIn(form) {
  const { holder } = form.dataset;
  const rules = structuredClone(saved.get(form));
  for (const row of rowsOf(form)) {
    const { feature, who } = row.dataset;
    const rule = ruleOf(row, holder);
    const place = rules[feature].findIndex((other) => other[holder] === who);
    if (place >= 0) rules[feature].splice(place, 1, ...(rule ? [rule] : []));
    else if (rule) rules[feature].push(rule);
  }
  return rules;
}

const changedIn = (form, rules) => Object.entries(rules).filter(
  ([feature, list]) => JSON.stringify(list) !== JSON.stringify(saved.get(form)[feature]),
);

/** Writes the sections that changed. After a refusal, the rest stays to be saved. */
async function save(form, rules, button) {
  button.disabled = true;
  try {
    for (const [feature, list] of changedIn(form, rules)) {
      const address = form.dataset.rights.replace('{feature}', encodeURIComponent(feature));
      await send('PUT', address, { [form.dataset.list]: list });
      saved.get(form)[feature] = list;
    }
    isLeaving = true;
    location.reload();
  } catch ({ reason }) {
    button.disabled = false;
    notices.error(reason || document.body.dataset.saveFailed);
  }
}

function show(row) {
  row.querySelector('[data-granted]').textContent = boxesOf(row).filter((box) => box.checked).length;
}

for (const form of forms) {
  form.addEventListener('change', ({ target }) => {
    const row = target.closest('[data-feature]');
    row.dataset.hasRule = '';
    show(row);
  });
  form.addEventListener('click', ({ target }) => {
    const row = target.closest('[data-removes-rule]')?.closest('[data-feature]');
    if (!row) return;
    delete row.dataset.hasRule;
    for (const box of boxesOf(row)) box.checked = false;
    show(row);
    boxesOf(row)[0].focus();
  });
  form.addEventListener('submit', (event) => {
    event.preventDefault();
    save(form, rulesIn(form), event.submitter);
  });
}

// The rights of the role shown, given to others: where it has no rule, theirs is
// taken away, or they would keep a right it doesn't have.
for (const copy of document.querySelectorAll('[data-copies-rights]')) {
  const [form] = forms;
  const button = copy.querySelector('button');
  const picked = () => [...copy.querySelectorAll('input:checked')].map((box) => box.value);
  const name = () => {
    const count = picked().length;
    button.textContent = button.dataset.label.replace('{count}', count);
    button.disabled = count === 0;
  };
  name();
  copy.addEventListener('change', name);
  copy.addEventListener('submit', async (event) => {
    event.preventDefault();
    if (!await asks(`${button.textContent} ?`)) return;
    const targets = picked();
    const rules = rulesIn(form);
    for (const [feature, list] of Object.entries(rules)) {
      const model = list.find((rule) => rule.roleId === copy.dataset.copiesRights);
      const copies = model ? targets.map((roleId) => ({ ...model, roleId })) : [];
      rules[feature] = [...list.filter((rule) => !targets.includes(rule.roleId)), ...copies];
    }
    save(form, rules, button);
  });
}

addEventListener('beforeunload', (event) => {
  if (!isLeaving && forms.some((form) => changedIn(form, rulesIn(form)).length)) event.preventDefault();
});
