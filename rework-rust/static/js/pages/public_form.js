// `/form/{id}` (`pages/public_form.html`): reads the form, shows one section at
// a time, checks the answers and sends them.
import { send } from 'kotbo/send';
import { dressForm, filled, made } from 'kotbo/public-look';

const root = document.querySelector('.pf-root');
const said = JSON.parse(root.dataset.said);
const visitor = JSON.parse(root.dataset.visitor);
const part = (name) => root.querySelector(`[data-form-${name}]`);

let form = null;
let section = 0;
let isSending = false;
/** Field id → a text, the texts picked, or for a grid its rows' picks. */
const answers = {};
let errors = {};

const sections = () => form.structure.sections?.length ? form.structure.sections : [{ id: 's0', title: '', description: '' }];
const fields = () => form.structure.fields ?? [];
const shownFields = () => fields().filter((field) => field.sectionIndex === section && field.type !== 'section_header');
const mustSignIn = () => form.requiresDiscordAuth === true && !visitor;

function refuse(why) {
  part('refusal').textContent = why;
  part('refusal').hidden = !why;
}

function check() {
  errors = {};
  for (const field of shownFields()) {
    const value = answers[field.id];
    if (field.required && (!value || (Array.isArray(value) && value.length === 0))) {
      errors[field.id] = said.pfm_required;
      continue;
    }
    if (field.type === 'email' && value && typeof value === 'string' && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(value)) {
      errors[field.id] = said.pfm_invalid_email;
    }
    if (field.type === 'number' && value !== undefined && value !== '') {
      const number = Number(value);
      const { min, max } = field.validation ?? {};
      if (min !== undefined && min !== null && number < min) errors[field.id] = filled(said.pfm_min, { value: min });
      if (max !== undefined && max !== null && number > max) errors[field.id] = filled(said.pfm_max, { value: max });
    }
  }
  for (const card of part('fields').children) {
    const error = errors[card.dataset.field];
    card.classList.toggle('pf-field--wrong', Boolean(error));
    card.querySelector('.pf-error').textContent = error ?? '';
    card.querySelector('.pf-error').hidden = !error;
  }
  return Object.keys(errors).length === 0;
}

/** An answer may send to another section than the next one. */
function sectionAfter() {
  for (const field of fields().filter((one) => one.sectionIndex === section)) {
    const answer = answers[field.id];
    if (!field.logic?.length || typeof answer !== 'string') continue;
    const rule = field.logic.find((one) => one.value === answer);
    if (rule) return rule.targetSectionIndex;
  }
  return section + 1;
}

function choice(kind, name, value, label, isPicked, onPick) {
  const input = made('input', { type: kind, name, value, checked: isPicked });
  input.addEventListener('change', () => onPick(input.checked));
  return made('label', { class: `pf-choice pf-choice--${kind}` }, input, made('i'), label === null ? null : made('span', {}, label));
}

function typed(field, type, placeholder) {
  const isLong = type === 'paragraph';
  const input = made(isLong ? 'textarea' : 'input', { id: field.id, class: 'pf-input', placeholder: placeholder ?? '', value: answers[field.id] ?? '' });
  if (isLong) input.rows = 4;
  else input.type = type;
  if (type === 'number') {
    if (field.validation?.min !== undefined && field.validation.min !== null) input.min = field.validation.min;
    if (field.validation?.max !== undefined && field.validation.max !== null) input.max = field.validation.max;
  }
  input.addEventListener('input', () => { answers[field.id] = input.value; });
  return input;
}

function grid(field, isMulti) {
  const picked = () => answers[field.id] ?? {};
  const columns = field.columns ?? [];
  const rows = (field.rows ?? []).map((row) => made('tr', {}, made('td', {}, row.label), columns.map((column) => {
    const held = picked()[row.id];
    const isPicked = isMulti ? (held ?? []).includes(column.id) : held === column.id;
    return made('td', {}, choice(isMulti ? 'checkbox' : 'radio', `${field.id}:${row.id}`, column.id, null, isPicked, (isOn) => {
      const next = { ...picked() };
      if (isMulti) next[row.id] = isOn ? [...(next[row.id] ?? []), column.id] : (next[row.id] ?? []).filter((one) => one !== column.id);
      else next[row.id] = column.id;
      answers[field.id] = next;
    }));
  })));
  return made('div', { class: 'pf-grid' }, made('table', {},
    made('thead', {}, made('tr', {}, made('th'), columns.map((column) => made('th', {}, column.label)))),
    made('tbody', {}, rows)));
}

function control(field) {
  const options = field.options ?? [];
  switch (field.type) {
    case 'short_text': return typed(field, 'text', field.placeholder);
    case 'email': return typed(field, 'email', field.placeholder || said.pfm_email_ph);
    case 'number': return typed(field, 'number', field.placeholder);
    case 'paragraph': return typed(field, 'paragraph', field.placeholder);
    case 'date': return typed(field, 'date');
    case 'time': return typed(field, 'time');
    case 'multiple_choice':
      return made('div', { class: 'pf-choices' }, options.map((option) => choice('radio', field.id, option, option, answers[field.id] === option, () => { answers[field.id] = option; })));
    case 'checkboxes':
      return made('div', { class: 'pf-choices' }, options.map((option) => choice('checkbox', field.id, option, option, (answers[field.id] ?? []).includes(option), (isOn) => {
        const held = answers[field.id] ?? [];
        answers[field.id] = isOn ? [...held, option] : held.filter((one) => one !== option);
      })));
    case 'dropdown': {
      const select = made('select', { id: field.id, class: 'pf-input pf-input--boxed' },
        made('option', { value: '', disabled: true }, said.pfm_select),
        options.map((option) => made('option', { value: option }, option)));
      select.value = answers[field.id] ?? '';
      select.addEventListener('change', () => { answers[field.id] = select.value; });
      return select;
    }
    case 'linear_scale': {
      const first = field.scaleMin ?? 1;
      const last = field.scaleMax ?? 5;
      const steps = Array.from({ length: Math.max(0, last - first + 1) }, (_, index) => String(first + index));
      return made('div', { class: 'pf-scale' },
        field.scaleMinLabel ? made('span', {}, field.scaleMinLabel) : null,
        made('div', {}, steps.map((step) => {
          const input = made('input', { type: 'radio', name: field.id, value: step, checked: answers[field.id] === step });
          input.addEventListener('change', () => { answers[field.id] = step; });
          return made('label', {}, input, made('b', {}, step));
        })),
        field.scaleMaxLabel ? made('span', {}, field.scaleMaxLabel) : null);
    }
    case 'multiple_choice_grid': return grid(field, false);
    case 'checkbox_grid': return grid(field, true);
    default: return null;
  }
}

function draw() {
  const all = sections();
  const here = all[section];
  const isLast = section === all.length - 1;

  part('progress').hidden = all.length < 2;
  part('bar').style.setProperty('width', `${Math.round(((section + 1) / all.length) * 100)}%`);
  part('step').textContent = `${section + 1} / ${all.length}`;

  const heading = part('section');
  heading.hidden = section === 0;
  heading.querySelector('h2').textContent = here?.title ?? '';
  heading.querySelector('p').textContent = here?.description ?? '';
  heading.querySelector('p').hidden = !here?.description;

  // Hidden until the visitor signs in, when the form asks for it.
  const isOpen = !mustSignIn();
  part('fields').replaceChildren(...(isOpen ? shownFields() : []).map((field) => made('div', { class: 'pf-card pf-field', data: { field: field.id } },
    made('label', { htmlFor: field.id, class: 'pf-field__label' }, field.label, field.required ? made('span', { class: 'pf-field__required' }, '*') : null),
    field.description ? made('p', { class: 'pf-field__description' }, field.description) : null,
    control(field),
    made('p', { class: 'pf-error', hidden: true }))));
  part('ends').hidden = !isOpen;
  part('privacy').hidden = !isLast;
  part('back').hidden = section === 0;
  part('next').textContent = isLast ? said.pfm_submit : said.pfm_next;
}

async function submit() {
  if (mustSignIn()) return refuse(said.pfm_auth_submit);
  if (!check()) return undefined;
  isSending = true;
  refuse('');
  const next = part('next');
  next.disabled = true;
  next.textContent = said.pfm_sending;
  try {
    const kind = form.formType === 'custom' ? 'custom-forms' : 'forms';
    // The fields with these ids are also told apart from the answers.
    await send('POST', `/api/public/${kind}/${encodeURIComponent(root.dataset.form)}/submit`, {
      data: answers,
      discordId: answers.discord_id || undefined,
      email: answers.email || undefined,
      username: answers.discord_username || undefined,
    });
    part('confirmation').textContent = form.theme?.confirmationText || said.pfm_sent_desc;
    part('shown').hidden = true;
    part('sent').hidden = false;
    window.scrollTo({ top: 0, behavior: 'smooth' });
  } catch (error) {
    refuse(error instanceof TypeError ? said.pfm_network : error.reason || said.pfm_send_failed);
    next.textContent = said.pfm_submit;
  } finally {
    isSending = false;
    next.disabled = false;
  }
  return undefined;
}

part('next').addEventListener('click', () => {
  if (isSending) return;
  if (mustSignIn()) {
    refuse(said.pfm_auth_continue);
    return;
  }
  if (!check()) return;
  const next = sectionAfter();
  if (next >= sections().length) {
    submit();
    return;
  }
  section = next;
  draw();
  window.scrollTo({ top: 0, behavior: 'smooth' });
});

part('back').addEventListener('click', () => {
  if (section === 0) return;
  section -= 1;
  draw();
  window.scrollTo({ top: 0, behavior: 'smooth' });
});

part('signs-out')?.addEventListener('click', async () => {
  await send('POST', '/api/auth/logout').catch(() => {});
  window.location.reload();
});

/** The signed-in visitor's id and name, in the fields that ask for them. */
function fillWhoAsks() {
  if (!visitor) return;
  const labelled = (field, ...words) => words.some((word) => (field.label ?? '').toLowerCase().includes(word));
  const idField = fields().find((field) => field.id === 'discord_id' || labelled(field, 'discord id'));
  if (idField && visitor.id) answers[idField.id] = visitor.id;
  const nameField = fields().find((field) => field.id === 'discord_username' || labelled(field, 'pseudo discord', 'discord username', 'nom discord'));
  if (nameField && visitor.username) answers[nameField.id] = visitor.username;
}

function image(name, address) {
  const holder = part(name);
  const picture = holder.matches('img') ? holder : holder.querySelector('img');
  if (!address) return;
  picture.src = address;
  holder.hidden = false;
}

function words(name, value) {
  part(name).textContent = value ?? '';
  part(name).hidden = !value;
}

async function load() {
  try {
    const response = await fetch(`/api/public/forms/${encodeURIComponent(root.dataset.form)}`, { headers: { Accept: 'application/json' } });
    if (!response.ok) throw new Error(String(response.status));
    form = await response.json();
    if (!form?.structure) throw new Error('no structure');
  } catch {
    part('missing').hidden = false;
    return;
  } finally {
    part('loading').hidden = true;
  }
  document.title = `${form.name ?? said.pfm_form} | Kotbo`;
  dressForm(root, form.theme, form.structure.headerColor, form.customCss);
  image('banner', form.theme?.bannerUrl);
  image('logo', form.theme?.logoUrl);
  part('name').textContent = form.name ?? '';
  words('description', form.description);
  words('welcome', form.theme?.welcomeText);
  if (part('account')) {
    const isRequired = form.requiresDiscordAuth === true;
    part('account').classList.toggle('pf-account--required', isRequired);
    part('required').hidden = !isRequired;
    part('recommended').hidden = isRequired;
  }
  fillWhoAsks();
  draw();
  part('shown').hidden = false;
}

load();
