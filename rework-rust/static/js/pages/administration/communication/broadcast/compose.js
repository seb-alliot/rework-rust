// `/admin/broadcast` (`pages/administration/broadcast.html`): the draft of an
// announcement. What the page shows of it follows its fields:
//   <… data-shown-when="later">   shown while that is true of the draft (`factsOf`)
//   <… data-written="summary">    holds what `wordsOf` says
// `pictures.js`, `text_tools.js` and `preview.js` change or read the same fields,
// and hear of a change by the `input` of the form.
import { asks, notices } from 'kotbo/notices';
import { show } from 'kotbo/live-parts';
import { every, onPage } from 'kotbo/page';
import { send } from 'kotbo/send';

const API = '/api/admin/broadcast';
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
/** A shortcut lands on a round time. */
const ROUNDED_TO = 5 * MINUTE;
const LONGEST_QUOTE = 140;
const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';

onPage('[data-broadcast]', (page, signal) => {
  const said = JSON.parse(page.dataset.said);
  const limits = JSON.parse(page.dataset.limits);
  const form = document.getElementById('announcement');
  const fields = form.elements;
  const confirmation = document.getElementById('bc-confirmation');
  const newTemplate = document.getElementById('bc-new-template');
  const options = form.querySelector('[data-options]');

  let isSending = false;
  let isSimulating = false;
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
  const shortDate = (value) => new Date(value).toLocaleString(LANGUAGE, { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });

  // ── What the fields hold ────────────────────────────────────────────────────
  const valueOf = (name) => fields[name].value.trim();
  const optionRows = () => [...options.querySelectorAll('input')];
  /** Those written, each one once. */
  const optionsWritten = () => [...new Set(optionRows().map(({ value }) => value.trim()).filter(Boolean))];

  function isDateInvalid() {
    const { value } = fields.sendsAt;
    return !value || new Date(value).getTime() < Date.now() - MINUTE;
  }

  /** Why the draft can't go out yet; empty when it can. */
  function whatIsMissing({ has_source: hasSource, failure }) {
    const poll = optionsWritten();
    const label = valueOf('feedbackLabel');
    if (!valueOf('message')) return said.cns_bc_need_message;
    if (!valueOf('messageEn')) return said.cns_bc_need_english;
    if (fields.titleEn.value.length > limits.title || fields.messageEn.value.length > limits.message || fields.footerEn.value.length > limits.footer) return said.cns_bc_over_english;
    if (fields.title.value.length > limits.title) return said.cns_bc_over_title;
    if (fields.message.value.length > limits.message) return said.cns_bc_over_message;
    if (fields.footerText.value.length > limits.footer) return said.cns_bc_over_footer;
    if (fields.poll.checked && (poll.length < limits.fewest_options || poll.length > limits.most_options || poll.some((option) => option.length > limits.option))) return said.cns_bc_need_poll;
    if (fields.feedback.checked && (!label || label.length > limits.option)) return said.cns_bc_need_label;
    if (fields.later.checked && isDateInvalid()) return said.cns_bc_need_date;
    if (failure) return failure;
    return hasSource ? '' : said.cns_bc_need_source;
  }

  // ── What the page shows of it ───────────────────────────────────────────────
  function factsOf(missing, { has_source: hasSource, failure }) {
    const later = fields.later.checked;
    return {
      incomplete: Boolean(missing),
      planned: !missing && later,
      ready: !missing && !later,
      later,
      now: !later,
      dateInvalid: later && isDateInvalid(),
      dateValid: later && !isDateInvalid(),
      poll: fields.poll.checked,
      feedback: fields.feedback.checked,
      asking: fields.poll.checked || fields.feedback.checked,
      unread: Boolean(failure),
      sourceless: !hasSource && !failure,
      simulated: Boolean(last?.dryRun),
      failed: Boolean(last && !last.dryRun && last.failures?.length),
      sending: isSending,
      idle: !isSending,
      drying: isSimulating,
      rested: !isSimulating,
    };
  }

  function wordsOf(missing, { has_source: hasSource, servers, failure }) {
    const later = fields.later.checked;
    const at = fields.sendsAt.value;
    const message = fields.message.value;
    const [image, thumbnail] = [valueOf('imageUrl'), valueOf('thumbnailUrl')];
    /** `both`, `one` picture or the other, or none. */
    const pictures = (one, other) => (image && thumbnail ? said.cns_bc_both_images : image ? one : thumbnail ? other : said.anx_type_text);
    const length = filled(said.cns_bc_chars, { n: message.length, max: limits.message });
    const when = !later ? said.cns_bc_send_now : at ? filled(said.cns_bc_planned_on, { date: shortDate(at) }) : said.cns_bc_date_unset;
    return {
      reason: missing,
      unread: failure ?? '',
      summary: [filled(said.cns_bc_bar_servers, { n: servers.toLocaleString(LANGUAGE) }), length, when].join(' · '),
      source: hasSource ? said.cbx_configured : failure ? '–' : said.cns_bc_not_configured,
      sourceAbout: said.cns_bc_pre_source_about,
      mode: !later ? said.cns_bc_pre_now : at ? filled(said.planning_reminder_at, { date: shortDate(at) }) : said.cns_bc_date_invalid,
      modeAbout: later ? said.cns_bc_pre_alone : said.cns_bc_pre_instant,
      length,
      pictures: pictures(said.cns_bc_image_attached, said.cns_bc_thumbnail_attached),
      sendAbout: !later ? said.cns_bc_send_final : at ? filled(said.cns_bc_send_planned, { date: fullDate(at) }) : said.cns_bc_date_required,
      title: fields.title.value || said.cns_bc_untitled,
      quote: message.trim() && filled(said.cns_bc_ok_quote, { text: message.slice(0, LONGEST_QUOTE) + (message.length > LONGEST_QUOTE ? '…' : '') }),
      confirmedMode: !later ? said.cns_bc_ok_final : at ? filled(said.ste_status_scheduled, { date: fullDate(at) }) : said.cns_bc_date_required,
      confirmedPictures: pictures(said.anx_type_image, said.giv_cfg_thumbnail_label),
    };
  }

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

  function drawAnswer() {
    const line = (text) => Object.assign(document.createElement('li'), { textContent: text });
    form.querySelector('[data-warnings]').replaceChildren(...(last?.warnings ?? []).map(line));
    form.querySelector('[data-failures]').replaceChildren(...(last?.failures ?? []).map(({ status, guildName, reason }) => {
      const model = form.querySelector(`[data-failure="${status}"]`) ?? form.querySelector('[data-failure="FAILED"]');
      const made = model.content.cloneNode(true);
      made.querySelector('b').textContent = guildName;
      made.querySelector('small').textContent = reason ?? '';
      return made;
    }));
  }

  function draw() {
    const about = known();
    const missing = whatIsMissing(about);
    const facts = factsOf(missing, about);
    const words = wordsOf(missing, about);
    for (const part of document.querySelectorAll('[data-shown-when]')) part.hidden = !facts[part.dataset.shownWhen];
    for (const part of document.querySelectorAll('[data-written]')) part.textContent = words[part.dataset.written];
    for (const counter of form.querySelectorAll('[data-counts]')) {
      const { counts, longest } = counter.dataset;
      const { length } = fields[counts].value;
      counter.textContent = `${length}/${longest}`;
      counter.classList.toggle('is-bad', length > Number(longest));
      fields[counts].setAttribute('aria-invalid', length > Number(longest));
    }
    fields.messageEn.setAttribute('aria-invalid', fields.messageEn.value.length > limits.message);
    fields.sendsAt.setAttribute('aria-invalid', facts.dateInvalid);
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

  form.addEventListener('submit', (event) => event.preventDefault());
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
    if ('simulates' in button.dataset) return simulate();
    if ('asksToSend' in button.dataset) return confirmation.showModal();
    if ('keeps' in button.dataset) return newTemplate.showModal();
    if (colour) fields.color.value = colour;
    else if (plans) fields.sendsAt.value = inputDate(PLANS[plans]());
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
    drawAnswer();
    changed();
    notices.success(said.cns_bc_draft_reset);
  }

  // ── Sending ─────────────────────────────────────────────────────────────────
  const orNone = (value) => value || undefined;
  const instant = (value) => new Date(value).toISOString();

  function payload(dryRun) {
    const asksSomething = fields.poll.checked || fields.feedback.checked;
    return {
      title: orNone(valueOf('title')),
      message: valueOf('message'),
      color: orNone(fields.color.value),
      thumbnailUrl: orNone(valueOf('thumbnailUrl')),
      imageUrl: orNone(valueOf('imageUrl')),
      footerText: orNone(valueOf('footerText')),
      translations: {
        en: { title: orNone(valueOf('titleEn')), message: valueOf('messageEn'), footerText: orNone(valueOf('footerEn')) },
      },
      pollOptions: fields.poll.checked ? optionsWritten() : undefined,
      pollClosesAt: asksSomething && fields.closesAt.value ? instant(fields.closesAt.value) : undefined,
      feedbackLabel: fields.feedback.checked ? orNone(valueOf('feedbackLabel')) : undefined,
      dryRun,
      scheduledAt: !dryRun && fields.later.checked && fields.sendsAt.value ? instant(fields.sendsAt.value) : undefined,
    };
  }

  const refusal = ({ reason }, usual) => notices.error((typeof reason === 'string' && reason) || usual);

  async function simulate() {
    isSimulating = true;
    draw();
    try {
      last = await send('POST', API, payload(true));
      drawAnswer();
      for (const warning of last.warnings ?? []) notices.warning(warning);
      notices.success(filled(said.cns_bc_dry_run_result, { count: known().servers.toLocaleString(LANGUAGE) }));
    } catch (cause) {
      refusal(cause, said.cns_bc_dry_run_error);
    } finally {
      isSimulating = false;
      draw();
    }
  }

  async function broadcast() {
    isSending = true;
    draw();
    try {
      last = await send('POST', API, payload(false));
      drawAnswer();
      confirmation.close();
      if (last.scheduled) notices.success(filled(said.cns_bc_scheduled, { date: fullDate(last.scheduledAt) }));
      else {
        notices.success(filled(said.cns_bc_sent, { success: last.successCount, failed: last.failCount, total: last.totalTargeted }));
        fields.message.value = '';
      }
      goTo('history');
      show(location.href, { isAsked: false });
    } catch (cause) {
      refusal(cause, said.cns_bc_send_error);
    } finally {
      isSending = false;
      changed();
    }
  }

  confirmation.querySelector('[data-sends]').addEventListener('click', broadcast);

  // ── Templates, and announcements taken back ─────────────────────────────────
  newTemplate.querySelector('form').addEventListener('submit', async (event) => {
    event.preventDefault();
    const { name } = event.target.elements;
    const saves = event.target.querySelector('.btn-primary');
    if (!name.value.trim()) return notices.error(said.cns_bc_template_name_required);
    saves.disabled = true;
    try {
      await send('POST', `${API}/templates`, { ...payload(false), name: name.value.trim() });
      newTemplate.close();
      name.value = '';
      notices.success(said.cns_bc_template_saved);
      show(location.href, { isAsked: false });
    } catch (cause) {
      refusal(cause, said.cns_bc_save_error);
    } finally {
      saves.disabled = false;
    }
  });

  function takeBack({ title, message, color, thumbnailUrl, imageUrl, footerText, translations, pollOptions, feedbackLabel }) {
    const { title: titleEn, message: messageEn, footerText: footerEn } = translations?.en ?? {};
    // The date and the questions of the draft before it don't come along.
    empty();
    const written = {
      title: title ?? '', message, color, thumbnailUrl: thumbnailUrl ?? '', imageUrl: imageUrl ?? '', footerText: footerText ?? '',
      titleEn: titleEn ?? fields.titleEn.defaultValue, messageEn: messageEn ?? '', footerEn: footerEn ?? fields.footerEn.defaultValue,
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
    const draft = button && known().drafts[button.dataset.takesBack];
    if (!draft) return;
    button.closest('dialog')?.close();
    takeBack(draft);
  }, { signal });

  document.addEventListener('kotbo:replaced', draw, { signal });
  setOptions(noOptions());
  draw();
});
