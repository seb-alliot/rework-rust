// The form of the automatic threads: what its settings amount to is shown as they are
// edited, and they can be copied from one server to another.
import { bodyOf } from 'kotbo/actions';
import { drawCondition } from 'kotbo/auto-thread-conditions';
import { acceptsAll, checkSettings, exampleName, readWritten, written } from 'kotbo/auto-thread-rules';
import { notices } from 'kotbo/notices';

const form = document.querySelector('#auto-thread');
const find = (wanted) => form.querySelector(wanted);
const language = document.documentElement.lang.startsWith('fr') ? 'fr' : 'en';
const reasons = { ...JSON.parse(form.closest('[data-reasons]').dataset.reasons), json_invalid: form.dataset.jsonInvalid };

const { conditions, namingMode, channelId, rejectMessage } = form.elements;
const rules = find('[data-naming-rules]');
const announce = (field, type = 'change') => field.dispatchEvent(new Event(type, { bubbles: true }));
const labelOf = (field) => field.selectedOptions[0]?.text ?? '';
const pickedLabel = (name) => find(`[name="${name}"]:checked`).closest('label').querySelector('.choice-card__label').textContent;

let condition = JSON.parse(conditions.value);
function showCondition() {
  drawCondition(find('[data-conditions]'), condition, keepCondition);
}
function keepCondition() {
  conditions.value = JSON.stringify(condition);
  announce(conditions, 'input');
}

let refusal = '';

function update() {
  const settings = bodyOf(form);
  const isUseless = acceptsAll(settings);
  const { refusal: code } = checkSettings(settings);
  refusal = code ? reasons[code] ?? code : '';
  const said = find('[data-refusal]');
  said.textContent = refusal;
  said.hidden = !refusal;

  const channel = channelId.value && labelOf(channelId);
  for (const one of form.querySelectorAll('[data-summary="channel"]')) {
    one.dataset.none ??= one.textContent;
    one.textContent = channel || one.dataset.none;
  }
  find('[data-summary="trigger"]').textContent = pickedLabel('trigger');
  find('[data-summary="naming"]').textContent = labelOf(namingMode);
  const isKept = settings.rejectAction === 'keep' || isUseless;
  const reject = find('[data-summary="reject"]');
  reject.textContent = isKept
    ? find('[name="rejectAction"][value="keep"]').closest('label').querySelector('.choice-card__label').textContent
    : `${pickedLabel('rejectAction')} · ${reject.dataset.after.replace('{count}', settings.rejectDelaySeconds)}`;
  const state = find('[data-summary="state"]');
  state.textContent = settings.enabled ? state.dataset.on : state.dataset.off;

  find('[data-thread-name]').textContent = exampleName(settings, language, form.dataset.count);
  find('[data-accepts-all]').hidden = !isUseless;
  find('[data-reject]').inert = isUseless;
  Object.assign(find('[data-reject-details]'), { hidden: isUseless, inert: isUseless });
  rejectMessage.placeholder = settings.rejectAction === 'delete' ? rejectMessage.dataset.deleted : rejectMessage.dataset.warned;
}

/** What a rule asks for, with what it starts with once its kind has changed. */
function followKind(rule, isNew) {
  const { type, value } = Object.fromEntries([...rule.querySelectorAll('[name]')].map((field) => [field.name, field]));
  if (isNew) value.value = type.value === 'template' ? value.dataset.template : '';
  value.placeholder = value.dataset[type.value] ?? '';
  value.setAttribute('aria-label', labelOf(type));
}

function setRules(wanted) {
  for (const rule of rules.querySelectorAll('[data-row]')) rule.remove();
  const add = rules.querySelector('[data-adds]');
  // The list keeps the count of what its button may add.
  add.disabled = false;
  for (const { type, value = '' } of wanted) {
    add.click();
    const rule = [...rules.querySelectorAll('[data-row]')].at(-1);
    const kind = rule.querySelector('[name="type"]');
    kind.value = type;
    announce(kind);
    rule.querySelector('[name="value"]').value = value;
  }
}

form.addEventListener('change', ({ target }) => {
  if (target.name === 'trigger' && target.value === 'custom' && !condition) {
    condition = { kind: 'group', op: 'all', children: [{ kind: 'rule', type: 'has_text' }] };
    showCondition();
    keepCondition();
  }
  if (target === namingMode && namingMode.value === 'custom' && !rules.querySelector('[data-row]')) {
    setRules(['{firstLine}', '{displayName}'].map((value) => ({ type: 'template', value })));
    namingMode.focus();
  }
  if (target.name === 'type' && target.closest('.naming-rule')) followKind(target.closest('.naming-rule'), true);
  update();
});
form.addEventListener('input', update);

// Before the form is sent.
form.addEventListener('submit', (event) => {
  update();
  if (!refusal || !channelId.value) return;
  event.preventDefault();
  event.stopPropagation();
  notices.error(refusal);
});

// The order of those of the channel, changed in its place: the edits stay.
const order = find('[data-order]');
function readyOrder() {
  const rows = [...order.children];
  rows.forEach((row, at) => {
    for (const button of row.querySelectorAll('[data-step]')) {
      const ids = rows.map(({ dataset }) => dataset.id);
      const to = at + Number(button.dataset.step);
      button.disabled = !ids[to];
      [ids[at], ids[to]] = [ids[to], ids[at]];
      button.dataset.body = JSON.stringify({ channelId: order.dataset.order, ids });
    }
  });
}
if (order) {
  order.addEventListener('kotbo:written', (event) => {
    event.preventDefault();
    const row = event.target.closest('li');
    if (event.target.dataset.step === '1') row.nextElementSibling.after(row);
    else row.previousElementSibling.before(row);
    // Once the button that wrote is turned on again.
    setTimeout(readyOrder);
  });
  readyOrder();
}

const tools = find('[data-json-tools]');
const area = tools.querySelector('textarea');
const file = tools.querySelector('[type="file"]');
const said = tools.querySelector('[data-json-said]');
const importer = tools.querySelector('[data-does="import"]');
const fillArea = (text) => {
  area.value = text;
  importer.disabled = !text.trim();
};

function textOfSettings() {
  const { settings, refusal: code } = checkSettings(bodyOf(form));
  if (code) notices.error(reasons[code] ?? code);
  return settings && written(settings);
}

function take(settings) {
  for (const name of ['name', 'namingMode', 'archiveMinutes', 'renamePermission', 'rejectDelaySeconds']) form.elements[name].value = settings[name];
  for (const name of ['enabled', 'allowBots']) form.elements[name].checked = settings[name];
  for (const name of ['trigger', 'rejectAction']) form.elements[name].value = settings[name];
  rejectMessage.value = settings.rejectMessage ?? '';
  condition = settings.conditions;
  conditions.value = JSON.stringify(condition);
  showCondition();
  setRules(settings.namingRules);
  for (const name of ['enabled', 'namingMode']) announce(form.elements[name]);
  for (const name of ['trigger', 'rejectAction']) announce(find(`[name="${name}"]:checked`));
}

const DOES = {
  async copy() {
    const text = textOfSettings();
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      said.textContent = tools.dataset.copied;
    } catch {
      notices.error(tools.dataset.refused);
    }
  },
  download() {
    const text = textOfSettings();
    if (!text) return;
    const href = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
    const name = form.elements.name.value.toLowerCase().replace(/[^a-z0-9]+/gi, '-') || 'config';
    Object.assign(document.createElement('a'), { href, download: `autothread-${name}.json` }).click();
    URL.revokeObjectURL(href);
  },
  async paste() {
    try {
      fillArea(await navigator.clipboard.readText());
    } catch {
      notices.error(tools.dataset.refused);
    }
  },
  open: () => file.click(),
  import() {
    const { settings, refusal: code } = readWritten(area.value);
    if (code) return notices.error(reasons[code] ?? code);
    take(settings);
    said.textContent = said.dataset.imported;
    importer.focus();
  },
};
tools.addEventListener('click', ({ target }) => {
  const does = target.closest('[data-does]')?.dataset.does;
  if (!does) return;
  said.textContent = '';
  DOES[does]();
});
area.addEventListener('input', () => fillArea(area.value));
file.addEventListener('change', async () => {
  if (file.files[0]) fillArea(await file.files[0].text());
  file.value = '';
});

showCondition();
for (const rule of rules.querySelectorAll('.naming-rule')) followKind(rule, false);
update();
