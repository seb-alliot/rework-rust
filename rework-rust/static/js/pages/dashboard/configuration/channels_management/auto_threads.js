// The form of the automatic threads: what its settings amount to is shown as they are
// edited, and they can be copied from one server to another.
import { bodyOf } from 'kotbo/actions';
import { drawCondition } from 'kotbo/auto-thread-conditions';
import { acceptsAll, checkSettings, exampleName, readWritten, written } from 'kotbo/auto-thread-rules';
import { notices } from 'kotbo/notices';

/** What a new name starts with. */
const USUAL_RULES = ['{firstLine}', '{displayName}'].map((value) => ({ type: 'template', value }));

// Its fields are around the forms of the rules that name the threads, in `part`.
function ready(form) {
  const part = document.querySelector('[data-part-of="auto-thread"]');
  const find = (wanted) => part.querySelector(wanted);
  const language = document.documentElement.lang.startsWith('fr') ? 'fr' : 'en';
  const reasons = { ...JSON.parse(part.closest('[data-reasons]').dataset.reasons), json_invalid: form.dataset.jsonInvalid };

  const { conditions, namingMode, channelId, rejectMessage } = form.elements;
  // Drawn again when one is moved or removed.
  const rules = () => [...part.querySelectorAll('.naming-rule')];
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

  /** Puts them in the place of those there are: the list is drawn again. */
  function sendRules(wanted) {
    const all = document.querySelector('#all-rules');
    all.elements.changes.value = JSON.stringify({ namingRules: wanted });
    all.requestSubmit();
  }

  /** What the form sends, with the rules as they are written. */
  const settingsOf = () => ({ namingRules: rules().map(bodyOf), ...bodyOf(form) });

  let refusal = '';

  function update() {
    const settings = settingsOf();
    const isUseless = acceptsAll(settings);
    const { refusal: code } = checkSettings(settings);
    refusal = code ? reasons[code] ?? code : '';
    const said = find('[data-refusal]');
    said.textContent = refusal;
    said.hidden = !refusal;

    const channel = channelId.value && labelOf(channelId);
    for (const one of part.querySelectorAll('[data-summary="channel"]')) {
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

  part.addEventListener('change', ({ target }) => {
    if (target.name === 'trigger' && target.value === 'custom' && !condition) {
      condition = { kind: 'group', op: 'all', children: [{ kind: 'rule', type: 'has_text' }] };
      showCondition();
      keepCondition();
    }
    if (target === namingMode && namingMode.value === 'custom' && !rules().length) sendRules(USUAL_RULES);
    if (target.name === 'type' && target.closest('.naming-rule')) followKind(target.closest('.naming-rule'), true);
    update();
  });
  part.addEventListener('input', update);
  part.addEventListener('kotbo:added', ({ target }) => {
    for (const rule of rules()) if (target.contains(rule)) followKind(rule, false);
    update();
  });

  // Before htmx sends the form.
  form.addEventListener('submit', (event) => {
    update();
    if (!refusal || !channelId.value) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    notices.error(refusal);
  }, true);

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
    const { settings, refusal: code } = checkSettings(settingsOf());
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
    for (const name of ['enabled', 'namingMode']) announce(form.elements[name]);
    for (const name of ['trigger', 'rejectAction']) announce(find(`[name="${name}"]:checked`));
    // Last: a new name may have asked for the usual ones.
    sendRules(settings.namingRules);
    update();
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
  for (const rule of rules()) followKind(rule, false);
  update();
}

// Drawn again after each change, or once its tab is opened.
const started = new WeakSet();
function start() {
  const form = document.querySelector('#auto-thread');
  if (!form || started.has(form)) return;
  started.add(form);
  ready(form);
}
start();
document.addEventListener('kotbo:added', start);
