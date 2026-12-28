// What the draft of an announcement holds, for `compose.js`: why it can't go out yet,
// and what the page says of it.
export const TITLE_EN = 'translations.en.title';
export const MESSAGE_EN = 'translations.en.message';
export const FOOTER_EN = 'translations.en.footerText';

const MINUTE = 60_000;
const LONGEST_QUOTE = 140;
const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';

const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, name) => values[name] ?? whole);
const shortDate = (value) => new Date(value).toLocaleString(LANGUAGE, { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });

/** `fields`: those of the form. `optionRows`: gives the fields of the poll. */
export function draftOf(fields, { said, limits, optionRows, fullDate }) {
  const valueOf = (name) => fields[name].value.trim();
  /** Those written, each one once. */
  const optionsWritten = () => [...new Set(optionRows().map(({ value }) => value.trim()).filter(Boolean))];

  function isDateInvalid() {
    const { value } = fields.scheduledAt;
    return !value || new Date(value).getTime() < Date.now() - MINUTE;
  }

  const isLonger = (name, longest) => fields[name].value.length > longest;

  /** Why the draft can't go out yet; empty when it can. */
  function whatIsMissing({ has_source: hasSource, failure }) {
    const poll = optionsWritten();
    const label = valueOf('feedbackLabel');
    if (!valueOf('message')) return said.cns_bc_need_message;
    if (!valueOf(MESSAGE_EN)) return said.cns_bc_need_english;
    if (isLonger(TITLE_EN, limits.title) || isLonger(MESSAGE_EN, limits.message) || isLonger(FOOTER_EN, limits.footer)) return said.cns_bc_over_english;
    if (isLonger('title', limits.title)) return said.cns_bc_over_title;
    if (isLonger('message', limits.message)) return said.cns_bc_over_message;
    if (isLonger('footerText', limits.footer)) return said.cns_bc_over_footer;
    if (fields.poll.checked && (poll.length < limits.fewest_options || poll.length > limits.most_options || poll.some((option) => option.length > limits.option))) return said.cns_bc_need_poll;
    if (fields.feedback.checked && (!label || label.length > limits.option)) return said.cns_bc_need_label;
    if (fields.later.checked && isDateInvalid()) return said.cns_bc_need_date;
    if (failure) return failure;
    return hasSource ? '' : said.cns_bc_need_source;
  }

  /** What is true of it, for `data-shown-when`. `last`: what the bot answered last. */
  function factsOf(missing, { has_source: hasSource, failure }, { last, isSending, isSimulating }) {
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
      simulated: Boolean(last?.isDry),
      failed: Boolean(last?.hasFailures),
      sending: isSending,
      idle: !isSending,
      drying: isSimulating,
      rested: !isSimulating,
    };
  }

  /** What is said of it, for `data-written`. */
  function wordsOf(missing, { has_source: hasSource, servers, failure }) {
    const later = fields.later.checked;
    const at = fields.scheduledAt.value;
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

  return { valueOf, optionsWritten, whatIsMissing, factsOf, wordsOf };
}
