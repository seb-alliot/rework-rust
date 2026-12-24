// The assistant of a rule of the tags' automod (`components/tag_automod/wizard.html`):
// its steps, and what it says of the rule as it is filled. The server draws the
// servers and who the rule touches, and reads what the form sends.
const texts = () => JSON.parse(document.querySelector('[data-tag-texts]')?.textContent ?? '{}');
const MAX_BULK = 20;
const LONGEST_TAG = 4;
const STEPS = ['target', 'response', 'preview', 'confirm'];

function lead(form) {
  const known = texts();
  const say = (name, values = {}) => (known[name] ?? name).replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');
  const dialog = form.closest('dialog');
  const fields = form.elements;
  const isEdit = 'isEdit' in form.dataset;
  const value = (name) => fields[name]?.value ?? '';

  // ── What it says of the target ──────────────────────────
  const isBulk = () => value('targetType') === 'TEXT' && value('bulk') === 'many';
  function bulkTags() {
    const entries = value('patterns').split(/[\s,;]+/).filter(Boolean);
    return { tags: [...new Set(entries.map((entry) => entry.toUpperCase()))], tooLong: entries.filter((entry) => entry.length > LONGEST_TAG) };
  }
  const patternMax = () => (value('matchMode') === 'REGEX' ? 100 : LONGEST_TAG);

  function targetReady() {
    if (value('targetType') === 'SERVER') return Boolean(value('targetGuildId'));
    if (isBulk()) {
      const { tags, tooLong } = bulkTags();
      return tags.length > 0 && tags.length <= MAX_BULK && !tooLong.length;
    }
    const pattern = value('pattern').trim();
    return Boolean(pattern) && pattern.length <= patternMax();
  }

  function targetLabel() {
    if (value('targetType') === 'SERVER') return value('targetName') || value('targetGuildId');
    if (isBulk()) return bulkTags().tags.map((tag) => say('cns_bc_ok_quote', { text: tag })).join(', ');
    return say('cns_bc_ok_quote', { text: value('pattern') });
  }

  // The name is proposed until it is written.
  fields.name.addEventListener('input', () => { fields.isNamed.value = '1'; });
  function proposeName() {
    if (value('isNamed')) return;
    const target = value('targetType') === 'SERVER' ? value('targetName') : value('pattern');
    fields.name.value = target ? say(value('effect') === 'ALLOW' ? 'tam_wiz_name_allow' : 'tam_wiz_name_block', { target }) : '';
  }

  function summary() {
    if (value('effect') === 'ALLOW') return say('tam_wiz_summary_allow', { target: targetLabel() });
    const action = value('action');
    const said = say('tam_wiz_summary_block', { target: targetLabel(), action: say(`action_${action}`) });
    const escalates = !['KICK', 'SOFTBAN', 'BAN'].includes(action) && fields.escalate.checked;
    return escalates ? `${said} ${say('tam_wiz_summary_escalate', { action: say(`action_${value('escalateAction')}`) })}` : said;
  }

  // ── The steps ───────────────────────────────────────────
  let { step } = form.dataset;
  const steps = () => (value('effect') === 'ALLOW' ? ['target', 'preview', 'confirm'] : STEPS);
  const button = (name) => dialog.querySelector(`[data-wizard-${name}]`);

  function follow() {
    const shown = steps();
    if (!shown.includes(step)) step = 'target';
    const at = shown.indexOf(step);
    for (const part of form.querySelectorAll('[data-wizard-step]')) part.hidden = part.dataset.wizardStep !== step;
    for (const mark of form.querySelectorAll('[data-step-mark]')) {
      const index = shown.indexOf(mark.dataset.stepMark);
      mark.hidden = index < 0;
      mark.querySelector('span').textContent = index < at ? '✓' : String(index + 1);
      mark.classList.toggle('tam-steps__done', index >= 0 && index < at);
      if (index === at) mark.setAttribute('aria-current', 'step');
      else mark.removeAttribute('aria-current');
    }
    button('back').hidden = at === 0;
    button('cancel').hidden = at !== 0;
    button('next').hidden = step === 'confirm';
    button('save').hidden = step !== 'confirm';

    // The target: a regex isn't offered for several tags at once.
    form.querySelector('[data-regex]').hidden = isBulk();
    if (isBulk() && value('matchMode') === 'REGEX') fields.matchMode.value = 'EXACT';
    const tooLong = value('targetType') === 'TEXT' && !isBulk() && value('pattern').trim().length > patternMax();
    fields.pattern.maxLength = patternMax();
    const patternSaid = form.querySelector('[data-pattern-said]');
    patternSaid.hidden = !tooLong;
    patternSaid.textContent = say('tam_wiz_pattern_too_long', { max: patternMax() });
    if (!isEdit) {
      const { tags, tooLong: long } = bulkTags();
      form.querySelector('[data-bulk-said]').textContent = long.length ? say('tam_wiz_bulk_too_long', { tags: long.join(', ') })
        : tags.length > MAX_BULK ? say('tam_wiz_bulk_too_many', { max: MAX_BULK })
          : say('tam_wiz_bulk_hint', { count: tags.length, max: MAX_BULK });
    }

    const question = form.querySelector('[data-response-question]');
    question.textContent = question.dataset.question.replace('{target}', targetLabel());
    fields.message.placeholder = JSON.parse(fields.message.dataset.placeholders)[value('action')] ?? '';
    proposeName();
    form.querySelector('[data-summary]').textContent = summary();

    const missing = step === 'target' && !targetReady() ? 'tam_wiz_need_target'
      : step === 'response' && value('action') === 'ROLE' && !value('roleId') ? 'tam_wiz_need_role' : '';
    button('next').disabled = Boolean(missing);
    button('next').title = missing ? say(missing) : '';
    button('save').disabled = !value('name').trim();
  }

  // Asked again only when the rule changed.
  let previewed = '';
  function preview() {
    const rule = new URLSearchParams([...new FormData(form)].filter(([name]) => name !== 'q')).toString();
    if (previewed === rule) return;
    previewed = rule;
    button('preview').click();
  }

  function go(delta) {
    const shown = steps();
    const target = shown[shown.indexOf(step) + delta];
    if (!target) return;
    step = target;
    follow();
    if (step === 'preview') preview();
  }

  button('back').addEventListener('click', () => go(-1));
  button('next').addEventListener('click', () => go(1));
  form.addEventListener('input', follow);
  form.addEventListener('change', follow);
  // What htmx put in it, or once it gave its buttons back.
  form.addEventListener('kotbo:added', () => {
    if (form.querySelector('#tag-preview .tam-note--warning')) previewed = '';
    follow();
  });
  form.addEventListener('htmx:afterRequest', () => setTimeout(follow));
  form.addEventListener('click', ({ target }) => {
    const variable = target.closest('[data-variable]');
    if (variable) fields.message.value += variable.dataset.variable;
    const server = target.closest('[data-server]');
    if (!server) return;
    fields.targetGuildId.value = server.dataset.server;
    fields.targetName.value = server.dataset.name;
    fields.targetIcon.value = server.dataset.icon;
    for (const option of form.querySelectorAll('[data-server]')) option.setAttribute('aria-selected', String(option === server));
    follow();
  });

  follow();
  if (step === 'preview') preview();
}

const led = new WeakSet();
function leadNew() {
  const form = document.getElementById('tag-wizard');
  if (!form || led.has(form)) return;
  led.add(form);
  lead(form);
}
document.addEventListener('kotbo:added', leadNew);
// htmx, which sends the preview, reads the page once it is there.
if (document.readyState === 'complete') leadNew();
else addEventListener('load', leadNew);
