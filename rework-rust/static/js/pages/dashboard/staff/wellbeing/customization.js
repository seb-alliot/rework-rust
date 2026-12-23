// What the cell words for itself, a block saved at a time: the bot answers what
// it kept, which the block then shows. The other tabs were written with the
// words of before: leaving this one after a change reads the page again.
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { shownTab } from './shown_tab.js';

const own = document.getElementById('wb-custom');
const usual = JSON.parse(own.dataset.usual);
let saved = JSON.parse(own.dataset.saved);
let isBusy = false;
let isChanged = false;

const blockOf = (kind) => own.querySelector(`[data-kind="${kind}"]`);
const itemsOf = (block) => [...block.querySelectorAll('[data-items] > [data-item]')];
const field = (within, name) => within.querySelector(`[name="${name}"]`);
/** A number typed, or none. */
const numberOf = (input) => (input.value.trim() === '' ? null : Number(input.value));
const blankOf = (block, which = 'blank') => block.querySelector(`template[data-${which}]`).content.firstElementChild.cloneNode(true);
/** The categories offered: the cell's, the usual ones while it wrote none. */
const categoriesOf = (custom) => (custom.categories.length > 0 ? custom.categories : usual);

function nameRemoval(within, label) {
  within.querySelector(':scope > [data-does$="remove"], :scope > .wb-resource__head > [data-does="remove"]')?.setAttribute('aria-label', own.dataset.removes.replace('{name}', label.value));
}

/** The plans a category may start a case with, as they were last saved. */
function offerPlans(select, picked = select.value) {
  select.replaceChildren(select.options[0], ...saved.taskPlans.map((plan) => new Option(plan.label, plan.id)));
  select.value = saved.taskPlans.some((plan) => plan.id === picked) ? picked : '';
  select.hidden = saved.taskPlans.length === 0;
}

function addTask(block, plan, task) {
  const line = blankOf(block, 'blank-task');
  field(line, 'taskLabel').value = task.label ?? '';
  field(line, 'dueDays').value = task.dueDays ?? '';
  nameRemoval(line, field(line, 'taskLabel'));
  plan.querySelector('[data-tasks]').append(line);
  return line;
}

const WRITTEN = {
  categories: {
    blank: { id: '', label: '', template: '' },
    write(item, category) {
      field(item, 'template').value = category.template ?? '';
      offerPlans(field(item, 'planId'), category.planId ?? '');
    },
    read: (item) => ({ id: item.dataset.id, label: field(item, 'label').value, template: field(item, 'template').value, planId: field(item, 'planId').value || null }),
  },
  tags: {
    blank: { id: '', label: '' },
    write() {},
    read: (item) => ({ id: item.dataset.id, label: field(item, 'label').value }),
  },
  crisisTasks: {
    blank: { label: '', dueHours: 24 },
    write(item, task) {
      field(item, 'dueHours').value = task.dueHours ?? '';
    },
    read: (item) => ({ label: field(item, 'label').value, dueHours: numberOf(field(item, 'dueHours')) }),
  },
  taskPlans: {
    blank: { id: '', label: '', tasks: [{ label: '', dueDays: null }] },
    write(item, plan, block) {
      for (const task of plan.tasks ?? []) addTask(block, item, task);
    },
    read: (item) => ({
      id: item.dataset.id,
      label: field(item, 'label').value,
      tasks: [...item.querySelectorAll('[data-task]')].map((task) => ({ label: field(task, 'taskLabel').value, dueDays: numberOf(field(task, 'dueDays')) })),
    }),
  },
  noteTemplates: {
    blank: { id: '', label: '', text: '' },
    write(item, template) {
      field(item, 'text').value = template.text ?? '';
    },
    read: (item) => ({ id: item.dataset.id, label: field(item, 'label').value, text: field(item, 'text').value }),
  },
};

function add(block, value) {
  const kind = block.dataset.kind;
  const item = blankOf(block);
  item.dataset.id = value.id ?? '';
  field(item, 'label').value = value.label ?? '';
  WRITTEN[kind].write(item, value, block);
  nameRemoval(item, field(item, 'label'));
  block.querySelector('[data-items]').append(item);
  return item;
}

/** What may be done in a block, given what it holds. */
function settle(block) {
  const items = itemsOf(block);
  block.querySelector('[data-does="add"]').disabled = items.length >= Number(block.dataset.most);
  block.querySelector('[data-does="save"]').disabled = isBusy || ('needsOne' in block.dataset && items.length === 0);
  for (const plan of block.dataset.kind === 'taskPlans' ? items : []) {
    plan.querySelector('[data-does="task-add"]').disabled = plan.querySelectorAll('[data-task]').length >= Number(block.dataset.mostTasks);
  }
  if (block.dataset.kind === 'crisisTasks') {
    block.querySelector('[data-when-usual]').hidden = !saved.crisisDefault;
    const back = block.querySelector('[data-does="usual-crisis"]');
    back.hidden = saved.crisisDefault;
    back.disabled = isBusy;
  }
}
const settleAll = () => own.querySelectorAll('[data-kind]').forEach(settle);

/** A block as the bot keeps it. */
function show(kind) {
  const block = blockOf(kind);
  block.querySelector('[data-items]').replaceChildren();
  for (const value of kind === 'categories' ? categoriesOf(saved) : saved[kind]) add(block, value);
}

/** The cell's words as the bot answered them, shown in the blocks it changed. */
function keep(customization, kinds) {
  saved = customization;
  isChanged = true;
  kinds.forEach(show);
  // A category starts a case with one of the plans saved.
  if (!kinds.includes('categories')) for (const item of itemsOf(blockOf('categories'))) offerPlans(field(item, 'planId'));
}

/** Whether the bot took it. */
async function work(written, kinds, said) {
  if (isBusy) return false;
  isBusy = true;
  settleAll();
  try {
    keep((await written()).customization, kinds);
    notices.success(said);
    return true;
  } catch (error) {
    notices.error((typeof error.reason === 'string' && error.reason) || own.dataset.failed);
    return false;
  } finally {
    isBusy = false;
    settleAll();
  }
}

const save = (kind, value) => work(() => send('PUT', own.dataset.api, { [kind]: value }), [kind], own.dataset.says);

own.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-does]');
  if (!button || button.disabled) return;
  const block = button.closest('[data-kind]');
  const does = button.dataset.does;
  if (does === 'take') {
    const source = button.closest('[data-source]');
    const kinds = [...source.querySelectorAll('input:checked')].map((kind) => kind.value);
    if (kinds.length === 0 || isBusy || !await asks(own.dataset.importAsks, { confirmLabel: own.dataset.importLabel })) return;
    work(() => send('POST', `${own.dataset.api}/import`, { guildId: source.dataset.source, kinds }), kinds, own.dataset.imported).then((isTaken) => {
      // Refused, what was picked stays to ask again.
      if (!isTaken) return;
      for (const kind of source.querySelectorAll('input:checked')) kind.checked = false;
      button.disabled = true;
    });
    return;
  }
  if (!block) return;
  const kind = block.dataset.kind;
  if (does === 'add') field(add(block, WRITTEN[kind].blank), 'label').focus();
  else if (does === 'remove') button.closest('[data-item]').remove();
  else if (does === 'task-add') field(addTask(block, button.closest('[data-item]'), { label: '', dueDays: null }), 'taskLabel').focus();
  else if (does === 'task-remove') button.closest('[data-task]').remove();
  else if (does === 'save') save(kind, itemsOf(block).map(WRITTEN[kind].read));
  else if (does === 'usual-crisis') save('crisisTasks', []);
  settle(block);
});
own.addEventListener('input', ({ target }) => {
  if (target.name === 'label') nameRemoval(target.closest('[data-item]'), target);
  else if (target.name === 'taskLabel') nameRemoval(target.closest('[data-task]'), target);
});
own.addEventListener('change', ({ target }) => {
  const source = target.closest('[data-source]');
  if (source) source.querySelector('[data-does="take"]').disabled = !source.querySelector('input:checked');
});

Object.keys(WRITTEN).forEach(show);
settleAll();

// The other tabs still show the words of before.
function leave() {
  const shown = shownTab();
  if (isChanged && shown !== 'custom') location.assign(`${location.pathname}?${new URLSearchParams({ tab: shown })}`);
}
document.addEventListener('click', ({ target }) => {
  if (target.closest('#wb [role="tab"], [data-shows-tab]')) queueMicrotask(leave);
});
document.addEventListener('keyup', ({ target }) => {
  if (target.closest?.('#wb [role="tab"]')) leave();
});
