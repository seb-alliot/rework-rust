// `/admin/broadcast` (`pages/administration/broadcast.html`): the draft of an
// announcement. What the page shows of it follows its fields:
//   <… data-shown-when="later">   shown while that is true of the draft (`factsOf`)
//   <… data-written="summary">    holds what `wordsOf` says
// `pictures.js`, `text_tools.js` and `preview.js` change or read the same fields,
// and hear of a change by the `input` of the form. htmx sends it: `kotbo:broadcast`
// tells what the bot answered.
import { asks, notices } from 'kotbo/notices';
import { show } from 'kotbo/live-parts';
import { every, onPage } from 'kotbo/page';
import { FOOTER_EN, MESSAGE_EN, TITLE_EN, draftOf } from './draft_state.js';

const SENDS = '/admin/broadcast/send';
const SIMULATES = '/admin/broadcast/simulate';
const TEMPLATE = 'bc-template';
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
/** A shortcut lands on a round time. */
const ROUNDED_TO = 5 * MINUTE;
const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';

onPage('[data-broadcast]', (page, signal) => {
  const said = JSON.parse(page.dataset.said);
  const limits = JSON.parse(page.dataset.limits);
  const form = document.getElementById('announcement');
  const fields = form.elements;
  const confirmation = document.getElementById('bc-confirmation');
  const newTemplate = document.getElementById('bc-new-template');
  const options = form.querySelector('[data-options]');

  /** Where the draft is being sent, if it is. */
  let sentTo = '';
  /** What the bot answered last, to a broadcast or to a dry run. */
  let last = null;

  const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, name) => values[name] ?? whole);
  let read = {};
  /** What the draft depends on, read again once the live part that holds it changed. */
  function known() {
    const element = document.querySelector('[data-known]');
    if (element && read.element !== element) read = { element, content: JSON.parse(element.dataset.known) };
    return read.content;
  }
  const goTo = (view) => document.querySelector(`[data-shows-panels="tab"] a[href="?tab=${view}"]`)?.click();

  const fullDate = (value) => new Date(value).toLocaleString(LANGUAGE);

  // ── What the page shows of it ───────────────────────────────────────────────
  const optionRows = () => [...options.querySelectorAll('input')];
  const draft = draftOf(fields, { said, limits, optionRows, fullDate });
  const { valueOf } = draft;

  const isColour = (value) => /^#[0-9a-f]{6}$/i.test(value);

  function drawColour() {
    const colour = fields.color.value;
    if (isColour(colour)) fields.picker.value = colour.toLowerCase();
    for (const button of form.querySelectorAll('[data-colour]')) button.setAttribute('aria-pressed', button.dataset.colour.toUpperCase() === colour.toUpperCase());
    confirmation.querySelector('[data-confirmed-colour]').style.background = isColour(colour) ? colour : '';
  }

  function drawOptions() {
    const rows = optionRows();
    const { fewest, most } = options.dataset;
    for (const [at, input] of rows.entries()) {
      input.placeholder = input.ariaLabel = filled(said.sm_placeholder_option_n, { n: at + 1 });
      input.nextElementSibling.hidden = rows.length <= Number(fewest);
    }
    form.querySelector('[data-adds-option]').hidden = rows.length >= Number(most);
  }

  function draw() {
    const about = known();
    const missing = draft.whatIsMissing(about);
    const isSending = sentTo === SENDS;
    const isSimulating = sentTo === SIMULATES;
    const facts = draft.factsOf(missing, about, { last, isSending, isSimulating });
    const words = draft.wordsOf(missing, about);
    for (const part of document.querySelectorAll('[data-shown-when]')) part.hidden = !facts[part.dataset.shownWhen];
    for (const part of document.querySelectorAll('[data-written]')) part.textContent = words[part.dataset.written];
    for (const counter of form.querySelectorAll('[data-counts]')) {
      const { counts, longest } = counter.dataset;
      const { length } = fields[counts].value;
      counter.textContent = `${length}/${longest}`;
      counter.classList.toggle('is-bad', length > Number(longest));
      fields[counts].setAttribute('aria-invalid', length > Number(longest));
    }
    fields[MESSAGE_EN].setAttribute('aria-invalid', fields[MESSAGE_EN].value.length > limits.message);
    fields.scheduledAt.setAttribute('aria-invalid', facts.dateInvalid);
    const setDisabled = (selector, isOff, why, usual = '') => {
      for (const button of document.querySelectorAll(selector)) {
        button.disabled = isOff;
        button.title = why || button.dataset.title || usual;
      }
    };
    setDisabled('[data-asks-to-send]', Boolean(missing) || isSending, missing);
    setDisabled('[data-simulates]', Boolean(missing) || isSimulating, missing);
    setDisabled('[data-sends]', isSending);
    const keeps = form.querySelector('[data-keeps]');
    keeps.disabled = !valueOf('message');
    keeps.title = keeps.disabled ? keeps.dataset.why : '';
    confirmation.querySelector('.modal__title').textContent = facts.later ? said.cns_bc_ok_plan : said.cns_bc_ok_send;
    drawColour();
    drawOptions();
  }

  /** After a change made by a script: the others hear of it too. */
  const changed = () => form.dispatchEvent(new Event('input'));

  // ── The fields ──────────────────────────────────────────────────────────────
  function addOption(value = '') {
    const row = form.querySelector('template[data-option]').content.cloneNode(true);
    row.querySelector('input').value = value;
    options.append(row);
  }

  function setOptions(values) {
    options.replaceChildren();
    for (const value of values) addOption(value);
  }

  const noOptions = () => Array(limits.fewest_options).fill('');

  /** Every field as the page opened with it. */
  function empty() {
    form.reset();
    setOptions(noOptions());
  }

  form.addEventListener('input', ({ target }) => {
    if (target === fields.picker) fields.color.value = target.value;
    // One or the other.
    if (target === fields.poll && target.checked) fields.feedback.checked = false;
    if (target === fields.feedback && target.checked) fields.poll.checked = false;
    draw();
  });
  // The buttons that ask for the date say when it has gone by.
  every(MINUTE, () => fields.later.checked && draw(), signal);

  const inputDate = (date) => new Date(date - date.getTimezoneOffset() * MINUTE).toISOString().slice(0, 16);
  const inHours = (hours) => new Date(Math.ceil((Date.now() + hours * HOUR) / ROUNDED_TO) * ROUNDED_TO);

  function atHour(hour, isTomorrow) {
    const date = new Date();
    date.setHours(hour, 0, 0, 0);
    if (isTomorrow || date.getTime() <= Date.now()) date.setDate(date.getDate() + 1);
    return date;
  }

  const PLANS = { '1h': () => inHours(1), '3h': () => inHours(3), tonight: () => atHour(20, false), tomorrow: () => atHour(10, true) };

  form.addEventListener('click', async ({ target }) => {
    const button = target.closest('button');
    if (!button) return;
    const { colour, plans, goesToView } = button.dataset;
    if (goesToView) return goTo(goesToView);
    if ('resets' in button.dataset) return reset();
    if ('asksToSend' in button.dataset) return confirmation.showModal();
    if ('keeps' in button.dataset) return newTemplate.showModal();
    if (colour) fields.color.value = colour;
    else if (plans) fields.scheduledAt.value = inputDate(PLANS[plans]());
    else if ('addsOption' in button.dataset) addOption();
    else if ('removesOption' in button.dataset) button.closest('li').remove();
    else return;
    changed();
  });

  async function reset() {
    const isTouched = valueOf('message') || (fields.title.value && fields.title.value !== fields.title.defaultValue);
    if (isTouched && !await asks(said.cns_bc_reset_ask, { tone: 'danger', confirmLabel: said.common_reset })) return;
    empty();
    last = null;
    changed();
    notices.success(said.cns_bc_draft_reset);
  }

  // ── Sending ─────────────────────────────────────────────────────────────────
  const instant = (value) => (value ? new Date(value).toISOString() : '');

  // The template takes the draft along.
  const isDraft = ({ id }) => id === form.id || id === TEMPLATE;
  document.addEventListener('htmx:configRequest', ({ target, detail: { parameters } }) => {
    if (!isDraft(target)) return;
    parameters.pollOptions = draft.optionsWritten().join('\n');
    parameters.pollClosesAt = instant(fields.pollClosesAt.value);
    parameters.scheduledAt = instant(fields.scheduledAt.value);
  }, { signal });

  form.addEventListener('htmx:beforeRequest', ({ detail }) => {
    sentTo = detail.requestConfig.path;
    draw();
  });
  form.addEventListener('htmx:afterRequest', () => {
    sentTo = '';
    draw();
  });

  form.addEventListener('kotbo:broadcast', ({ detail }) => {
    last = detail;
    if (detail.isDry) {
      for (const warning of detail.warnings) notices.warning(warning);
      return;
    }
    confirmation.close();
    if (detail.scheduledAt) notices.success(filled(said.cns_bc_scheduled, { date: fullDate(detail.scheduledAt) }));
    else {
      fields.message.value = '';
      changed();
    }
    goTo('history');
    show(location.href, { isAsked: false });
  });

  // ── Templates, and announcements taken back ─────────────────────────────────
  function takeBack({ title, message, color, thumbnailUrl, imageUrl, footerText, translations, pollOptions, feedbackLabel }) {
    const { title: titleEn, message: messageEn, footerText: footerEn } = translations?.en ?? {};
    // The date and the questions of the draft before it don't come along.
    empty();
    const written = {
      title: title ?? '', message, color, thumbnailUrl: thumbnailUrl ?? '', imageUrl: imageUrl ?? '', footerText: footerText ?? '',
      [TITLE_EN]: titleEn ?? fields[TITLE_EN].defaultValue, [MESSAGE_EN]: messageEn ?? '', [FOOTER_EN]: footerEn ?? fields[FOOTER_EN].defaultValue,
    };
    for (const [name, value] of Object.entries(written)) fields[name].value = value;
    if (pollOptions?.length) {
      fields.poll.checked = true;
      setOptions(pollOptions);
    } else if (feedbackLabel) {
      fields.feedback.checked = true;
      fields.feedbackLabel.value = feedbackLabel;
    }
    changed();
    goTo('compose');
    notices.success(said.cns_bc_content_loaded);
  }

  document.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-takes-back]');
    const kept = button && known().drafts[button.dataset.takesBack];
    if (!kept) return;
    button.closest('dialog')?.close();
    takeBack(kept);
  }, { signal });

  document.addEventListener('kotbo:replaced', draw, { signal });
  setOptions(noOptions());
  draw();
});
