// The controls of the editor in sentences: `ValueField.svelte`,
// `RoleFilterField.svelte`, `ChannelFilterField.svelte`, `ScheduleField.svelte`,
// `MemberDaysField.svelte`, `ReactionFilterFields.svelte`, the trigger notices
// and `StepMessagePreview.svelte`.
//
// A control calls `onChange(value, quiet)`: `quiet` while one types, so that the
// editor keeps the field (and its caret) instead of drawing everything again.
import { tokensOfType, findToken } from '../../../../shared/workflow/library.js';
import { DEFAULT_SCHEDULE, cronToSchedule, isValidCron, scheduleToCron } from '../../../../shared/workflow/cron.js';
import { MAX_MEMBER_DAYS, parseMessageFilter } from '../../../../shared/workflow/catalog.js';
import { bare, editing, el, fill, icon, text } from './dom.js';

// ── A hole of a sentence ─────────────────────────────────────────────────────

function isEmptyValue(value) {
  if (!value) return true;
  if (value.from === 'text') return value.template.trim() === '';
  if (value.from === 'role') return !value.roleId;
  if (value.from === 'channel') return !value.channelId;
  if (value.from === 'context') return !value.path;
  return false;
}

function chipClass(value, optional) {
  return `wf-chip${isEmptyValue(value) && !optional ? ' wf-chip--missing' : ''}`;
}

/** `ValueField.svelte`: the control follows the kind of the field. */
export function valueField({ kind, value, triggerType, placeholder = '', label = '', optional = false, onChange }) {
  const named = label || undefined;

  if (kind === 'richtext') {
    const input = el('input', {
      type: 'text',
      class: `${chipClass(value, optional)} wf-chip--text`,
      'aria-label': named,
      placeholder,
      value: value?.from === 'text' ? value.template : '',
    });
    input.addEventListener('input', () => {
      const next = { from: 'text', template: input.value };
      input.className = `${chipClass(next, optional)} wf-chip--text`;
      onChange(next, true);
    });
    const tokens = ['String', 'Number', 'Member', 'Channel', 'Role'].flatMap((type) => tokensOfType(triggerType, type));
    const insert = (path) => {
      const template = input.value;
      const at = input.selectionStart ?? template.length;
      input.value = `${template.slice(0, at)}{${path}}${template.slice(at)}`;
      input.className = `${chipClass({ from: 'text', template: input.value }, optional)} wf-chip--text`;
      onChange({ from: 'text', template: input.value }, true);
      input.focus();
      const caret = at + path.length + 2;
      input.setSelectionRange(caret, caret);
    };
    return el('span', { class: 'wf-rich' },
      input,
      tokens.length > 0 && el('span', { class: 'wf-rich__tokens' },
        el('span', { class: 'wf-quiet' }, text.wf_insert),
        tokens.slice(0, 8).map((token) => el('button', { type: 'button', class: 'wf-token', onclick: () => insert(token.path) }, token.label)),
      ),
    );
  }

  if (kind === 'number') {
    const input = el('input', {
      type: 'number',
      class: `${chipClass(value, optional)} wf-chip--number`,
      'aria-label': named,
      placeholder: placeholder || '0',
      value: value?.from === 'number' ? value.value : '',
    });
    input.addEventListener('input', () => {
      const next = { from: 'number', value: Number(input.value) };
      input.className = `${chipClass(next, optional)} wf-chip--number`;
      onChange(next, true);
    });
    return input;
  }

  if (kind === 'roles') {
    return el('span', { class: 'wf-roles' }, roleFilterField({
      compact: true,
      emptyLabel: text.wf_choose_role,
      value: value?.from === 'text' ? value.template.split(',') : [],
      onChange: (ids) => onChange({ from: 'text', template: ids.join(',') }),
    }));
  }

  if (kind === 'color') {
    const input = el('input', {
      type: 'color',
      class: 'wf-color',
      'aria-label': named,
      value: value?.from === 'text' ? value.template : '#5865F2',
    });
    input.addEventListener('input', () => onChange({ from: 'text', template: input.value }, true));
    return input;
  }

  // A pick: a value of the trigger, or a role or channel of the server.
  const choices = kind === 'member' ? tokensOfType(triggerType, 'Member')
    : kind === 'role' ? tokensOfType(triggerType, 'Role')
      : kind === 'channel' ? tokensOfType(triggerType, 'Channel')
        : kind === 'message' ? tokensOfType(triggerType, 'Message')
          : [];
  const selected = !value ? ''
    : value.from === 'context' ? (value.path ? `ctx:${value.path}` : '')
      : value.from === 'role' ? `lit:${value.roleId}`
        : value.from === 'channel' ? `lit:${value.channelId}`
          : '';
  const emptyLabel = optional && placeholder ? placeholder
    : kind === 'role' ? text.wf_choose_role
      : kind === 'channel' ? text.wf_choose_channel
        : kind === 'message' ? text.wf_choose_message
          : text.wf_choose_member;
  const select = el('select', { class: `${chipClass(value, optional)} wf-chip--pick`, 'aria-label': named },
    el('option', { value: '', disabled: !optional }, emptyLabel),
    choices.length > 0 && el('optgroup', { label: text.wf_from_trigger },
      choices.map((token) => el('option', { value: `ctx:${token.path}` }, token.label))),
    kind === 'role' && editing.roles.length > 0 && el('optgroup', { label: text.wf_server_roles },
      editing.roles.map((role) => el('option', { value: `lit:${role.id}` }, `@${bare(role.name)}`))),
    kind === 'channel' && editing.channels.length > 0 && el('optgroup', { label: text.wf_server_channels },
      editing.channels.map((channel) => el('option', { value: `lit:${channel.id}` }, `#${bare(channel.name)}`))),
  );
  select.value = selected;
  select.addEventListener('change', () => {
    const raw = select.value;
    // An optional field set back to empty (« the whole server » for a variable).
    if (raw === '') onChange({ from: 'context', path: '' });
    else if (raw.startsWith('ctx:')) onChange({ from: 'context', path: raw.slice(4) });
    else onChange(kind === 'role' ? { from: 'role', roleId: raw.slice(4) } : { from: 'channel', channelId: raw.slice(4) });
  });
  return el('span', { class: 'wf-pick' }, select, icon('chevron-down', 12, 'wf-pick__arrow'));
}

// ── Lists of roles and channels ─────────────────────────────────────────────

function idsOf(value) {
  return Array.isArray(value) ? value.filter((id) => typeof id === 'string' && id !== '') : [];
}

/** Chips of what is picked, and a list to add one. */
function pickedList({ title, selected, labels, groups, allLabel, unknown, removeLabel, addLabel, compact, onChange }) {
  const add = el('select', { class: 'input input--sm wf-picked__add', 'aria-label': addLabel },
    el('option', { value: '' }, addLabel),
    groups.map(({ label, options }) => {
      const left = options.filter((option) => !selected.includes(option.id));
      const items = left.map((option) => el('option', { value: option.id }, option.label));
      if (label === null) return items;
      return options.length > 0 && el('optgroup', { label }, items);
    }),
  );
  add.addEventListener('change', () => {
    const id = add.value;
    if (id && !selected.includes(id)) onChange([...selected, id]);
  });
  return el('div', { class: 'wf-picked' },
    !compact && el('p', { class: 'wf-label' }, title),
    el('div', { class: 'wf-picked__chips' },
      selected.length === 0
        ? el('span', { class: 'wf-quiet' }, allLabel)
        : selected.map((id) => el('button', {
          type: 'button',
          class: 'wf-picked__chip',
          'aria-label': fill(removeLabel, { name: labels.get(id) ?? id }),
          onclick: () => onChange(selected.filter((entry) => entry !== id)),
        }, el('span', {}, labels.get(id) ?? unknown), icon('x', 10)))),
    add,
  );
}

/** `RoleFilterField.svelte`: empty, the trigger listens to every role. */
export function roleFilterField({ value, onChange, compact = false, emptyLabel }) {
  const options = editing.roles.map((role) => ({ id: role.id, label: `@${bare(role.name)}` }));
  return pickedList({
    title: text.wf_role_filter_label,
    selected: idsOf(value),
    labels: new Map(options.map((option) => [option.id, option.label])),
    groups: [{ label: null, options }],
    allLabel: emptyLabel ?? text.wf_role_filter_all,
    unknown: text.wf_role_filter_unknown,
    removeLabel: text.wf_role_filter_remove,
    addLabel: text.wf_role_filter_add,
    compact,
    onChange,
  });
}

/** `ChannelFilterField.svelte`: a category covers its channels, a channel its threads. */
export function channelFilterField({ value, onChange, compact = false }) {
  const categories = editing.categories.map((category) => ({ id: category.id, label: bare(category.name).toUpperCase() }));
  const channels = editing.channels.map((channel) => ({ id: channel.id, label: `# ${bare(channel.name)}` }));
  const voice = editing.voice.map((channel) => ({ id: channel.id, label: `🔊 ${bare(channel.name)}` }));
  return pickedList({
    title: text.wf_channel_filter_label,
    selected: idsOf(value),
    labels: new Map([...categories, ...channels, ...voice].map((option) => [option.id, option.label])),
    groups: [
      { label: text.wf_channel_filter_categories, options: categories },
      { label: text.wf_channel_filter_text, options: channels },
      { label: text.wf_channel_filter_voice, options: voice },
    ],
    allLabel: text.wf_channel_filter_all,
    unknown: text.wf_channel_filter_unknown,
    removeLabel: text.wf_channel_filter_remove,
    addLabel: text.wf_channel_filter_add,
    compact,
    onChange,
  });
}

// ── Trigger settings ────────────────────────────────────────────────────────

const WEEKDAYS = () => [
  text.wf_day_sunday, text.wf_day_monday, text.wf_day_tuesday, text.wf_day_wednesday,
  text.wf_day_thursday, text.wf_day_friday, text.wf_day_saturday,
];

const FREQUENCIES = () => [
  ['hourly', text.wf_freq_hourly],
  ['daily', text.wf_freq_daily],
  ['weekly', text.wf_freq_weekly],
  ['monthly', text.wf_freq_monthly],
];

/**
 * `ScheduleField.svelte`: frequency and time picked from lists, the cron
 * pattern deduced; the raw pattern for what they can't say. `rawMode` is kept
 * by the editor across its redraws.
 */
export function scheduleField({ value, zone, rawMode, onRawMode, onChange }) {
  const preset = cronToSchedule(value);
  const showRaw = rawMode || (value.trim() !== '' && preset === null);
  const current = preset ?? DEFAULT_SCHEDULE;
  const patch = (change, quiet = false) => onChange(scheduleToCron({ ...current, ...change }), quiet);
  const box = el('div', { class: 'wf-schedule' });

  if (showRaw) {
    const invalid = () => value.trim() !== '' && !isValidCron(value);
    const input = el('input', { type: 'text', class: 'input input--sm wf-mono wf-schedule__raw', 'aria-label': text.wf_schedule_cron, placeholder: '0 9 * * *', value });
    const hint = el('span', { class: 'wf-small wf-quiet' });
    const refresh = () => {
      input.classList.toggle('is-invalid', invalid());
      hint.textContent = invalid() ? text.wf_schedule_invalid : text.wf_schedule_raw_hint;
    };
    input.addEventListener('input', () => {
      value = input.value;
      refresh();
      onChange(input.value, true);
    });
    refresh();
    box.append(input, hint);
    if (preset !== null) {
      box.append(el('button', { type: 'button', class: 'wf-link', onclick: () => onRawMode(false) }, text.wf_schedule_simple));
    }
  } else {
    const frequency = el('select', { class: 'input input--sm', 'aria-label': text.wf_schedule_frequency },
      FREQUENCIES().map(([each, label]) => el('option', { value: each }, label)));
    frequency.value = current.frequency;
    frequency.addEventListener('change', () => patch({ frequency: frequency.value }));
    box.append(frequency);
    if (current.frequency === 'weekly') {
      const weekday = el('select', { class: 'input input--sm', 'aria-label': text.wf_schedule_weekday },
        WEEKDAYS().map((label, index) => el('option', { value: index }, label)));
      weekday.value = String(current.weekday);
      weekday.addEventListener('change', () => patch({ weekday: Number(weekday.value) }));
      box.append(weekday);
    }
    if (current.frequency === 'monthly') {
      const day = el('select', { class: 'input input--sm', 'aria-label': text.wf_schedule_monthday },
        Array.from({ length: 31 }, (_, index) => el('option', { value: index + 1 }, fill(text.wf_schedule_day, { n: index + 1 }))));
      day.value = String(current.day);
      day.addEventListener('change', () => patch({ day: Number(day.value) }));
      box.append(day);
    }
    if (current.frequency === 'hourly') {
      const minute = el('input', { type: 'number', min: 0, max: 59, class: 'input input--sm wf-narrow', 'aria-label': text.wf_schedule_at_minute, value: current.minute });
      minute.addEventListener('input', () => patch({ minute: Number(minute.value) }, true));
      box.append(el('span', { class: 'wf-quiet' }, text.wf_schedule_at_minute), minute);
    } else {
      const time = el('input', {
        type: 'time',
        class: 'input input--sm wf-time',
        'aria-label': text.wf_schedule_time,
        value: `${String(current.hour).padStart(2, '0')}:${String(current.minute).padStart(2, '0')}`,
      });
      time.addEventListener('input', () => {
        const [hour, minute] = time.value.split(':').map(Number);
        if (!Number.isNaN(hour) && !Number.isNaN(minute)) patch({ hour, minute }, true);
      });
      box.append(el('span', { class: 'wf-quiet' }, text.wf_schedule_at), time);
    }
    box.append(el('button', { type: 'button', class: 'wf-link wf-link--quiet', onclick: () => onRawMode(true) }, text.wf_schedule_advanced));
  }
  // The pattern runs in the server's time zone, not the browser's.
  if (zone) box.append(el('span', { class: 'wf-small wf-quiet wf-whole' }, fill(text.wf_schedule_timezone, { zone })));
  return box;
}

/** `MemberDaysField.svelte`: « after 30 days on the server ». */
export function memberDaysField({ triggerType, value, onChange }) {
  const tenure = triggerType === 'OnMemberTenure';
  const input = el('input', { type: 'number', min: 1, max: MAX_MEMBER_DAYS, step: 1, class: 'input input--sm wf-narrow', value: Number(value) || '' });
  input.addEventListener('input', () => onChange(Math.trunc(Number(input.value)), true));
  return el('div', { class: 'wf-days' },
    el('label', { class: 'wf-days__row' },
      el('span', {}, text.wf_member_days_prefix),
      input,
      el('span', {}, tenure ? text.wf_member_days_tenure : text.wf_member_days_inactive)),
    el('p', { class: 'wf-small wf-quiet' }, tenure ? text.wf_member_days_tenure_hint : text.wf_member_days_inactive_hint),
  );
}

/** `ReactionFilterFields.svelte`: messages and emojis, free text the bot reads. */
export function reactionFilterFields({ messages, emojis, onChange }) {
  const messageInput = el('input', { type: 'text', class: 'input input--sm', placeholder: text.wf_message_filter_placeholder, value: typeof messages === 'string' ? messages : '' });
  const unreadable = el('span', { class: 'wf-small wf-warning-text' }, text.wf_message_filter_unreadable);
  const refresh = () => {
    unreadable.hidden = !(messageInput.value.trim() !== '' && parseMessageFilter(messageInput.value).length === 0);
  };
  messageInput.addEventListener('input', () => {
    refresh();
    onChange('messages', messageInput.value, true);
  });
  refresh();
  const emojiInput = el('input', { type: 'text', class: 'input input--sm', placeholder: text.wf_emoji_filter_placeholder, value: typeof emojis === 'string' ? emojis : '' });
  emojiInput.addEventListener('input', () => onChange('emojis', emojiInput.value, true));
  return el('div', { class: 'wf-reaction' },
    el('label', { class: 'wf-field' }, el('span', { class: 'wf-label' }, text.wf_message_filter_label), messageInput, unreadable),
    el('label', { class: 'wf-field' }, el('span', { class: 'wf-label' }, text.wf_emoji_filter_label), emojiInput),
  );
}

// ── Notices of some triggers ────────────────────────────────────────────────

function notice(warning, words, link) {
  return el('p', { class: `wf-hint${warning ? ' wf-hint--warning' : ''}` },
    icon(warning ? 'alert-triangle' : 'info', 14),
    el('span', {}, words, link && ' ', link && el('a', { href: link.href }, link.label)));
}

/** Where the other pages of the server are: `/dashboard/{id}`. */
function pageOf(path, here) {
  return here.replace(/\/[^/]+$/, path);
}

/** `FunTriggerNotice.svelte`: the fun module and a game's channel are needed. */
export async function funTriggerNotice(api, here) {
  const modules = { href: pageOf('/modules', here), label: text.wf_fun_notice_modules_link };
  if (editing.off.includes('fun')) return notice(true, text.wf_fun_notice_module_off, modules);
  // Quiet: a member without the fun page may still edit the automations.
  let channels = null;
  try {
    const answer = await fetch(`${api}/fun`, { credentials: 'same-origin', headers: { Accept: 'application/json' } });
    const body = answer.ok ? await answer.json() : null;
    if (body?.config) {
      channels = { guessNumber: Boolean(body.config.funGuessNumberChannelId), emojiRiddle: Boolean(body.config.funEmojiRiddleChannelId) };
    }
  } catch {
    channels = null;
  }
  if (!channels) return null;
  const fun = { href: pageOf('/fun', here), label: text.wf_fun_notice_fun_link };
  if (!channels.guessNumber && !channels.emojiRiddle) return notice(true, text.wf_fun_notice_no_channel, fun);
  if (channels.guessNumber !== channels.emojiRiddle) {
    return notice(false, channels.guessNumber ? text.wf_fun_notice_only_guess : text.wf_fun_notice_only_riddle, fun);
  }
  return null;
}

/** `InviteTriggerNotice.svelte`: the logs module spots the invitation used. */
export function inviteTriggerNotice(here) {
  if (editing.off.includes('logs')) {
    return notice(true, text.wf_invite_notice_module_off, { href: pageOf('/modules', here), label: text.wf_fun_notice_modules_link });
  }
  return notice(false, text.wf_invite_notice_permission);
}

/** `ReputationTriggerNotice.svelte`. */
export function reputationTriggerNotice(here) {
  if (editing.off.includes('reputation')) {
    return notice(true, text.wf_reputation_notice_module_off, { href: pageOf('/modules', here), label: text.wf_fun_notice_modules_link });
  }
  return notice(false, text.wf_reputation_notice_info);
}

// ── What Discord will show ──────────────────────────────────────────────────

const ROOT_EXAMPLES = {
  Member: () => 'Alice',
  Channel: () => text.wfp_channel,
  Role: () => text.wfp_role,
  Message: () => text.wfp_message,
  Number: () => '5',
  Boolean: () => text.wfp_yes,
};

const PROPERTY_EXAMPLES = {
  displayName: () => 'Alice', tag: () => 'alice', id: () => '123456789012345678',
  accountAgeDays: () => '120', joinedDaysAgo: () => '0', riskScore: () => '0',
  serverTag: () => 'KTB', roleCount: () => '3', level: () => '12',
  isBot: () => text.wfp_no, roles: () => text.wfp_role, content: () => text.wfp_message,
  author: () => 'Alice', channel: () => text.wfp_channel, length: () => '16',
  name: () => text.wfp_channel, categoryName: () => 'Discussion', memberCount: () => '250',
  hour: () => '14', weekday: () => text.anx_rep_day_1, coins: () => '100', memberToday: () => '1', memberThisHour: () => '1',
};

/** `previewTemplate` of `workflowPreview.ts`, as one text. */
export function previewText(template, triggerType, guildName) {
  return String(template).split(/(\{[a-zA-Z0-9_.]+\})/).map((piece) => {
    const token = piece.startsWith('{') ? findToken(triggerType, piece.slice(1, -1)) : undefined;
    if (!token) return piece;
    if (token.path === 'guild.name') return guildName || text.wfp_guild;
    if (!token.root) {
      const example = PROPERTY_EXAMPLES[token.path.slice(token.path.lastIndexOf('.') + 1)];
      if (example) return example();
    }
    return ROOT_EXAMPLES[token.type]?.() ?? token.label;
  }).join('');
}

/**
 * `StepMessagePreview.svelte`: the message, the variables filled by an example,
 * in the page's `<template data-message-preview>`.
 */
export function messagePreview(step, triggerType, guildName) {
  const model = document.querySelector('template[data-message-preview]');
  if (!model) return el('span');
  const preview = model.content.firstElementChild.cloneNode(true);
  const render = (ref) => (ref?.from === 'text' ? previewText(ref.template, triggerType, guildName) : '');
  const channelId = step.values.channel?.from === 'channel' ? step.values.channel.channelId : null;
  const channel = editing.channels.find((each) => each.id === channelId);
  preview.querySelector('.discord-message-preview__channel').textContent = `#${channel ? bare(channel.name) : text.wfp_channel}`;
  const content = preview.querySelector('.discord-message-preview__content');
  const embed = preview.querySelector('.discord-embed-preview');
  if (step.action !== 'SendEmbed') {
    content.textContent = render(step.values.text);
    embed.remove();
    return preview;
  }
  const words = render(step.values.content);
  content.textContent = words;
  content.hidden = !words;
  const color = step.values.color?.from === 'text' && /^#[0-9a-f]{6}$/i.test(step.values.color.template) ? step.values.color.template : '#5865f2';
  embed.style.setProperty('--embed-color', color);
  const title = render(step.values.title);
  const description = render(step.values.description);
  embed.querySelector('.discord-embed-preview__title').textContent = title;
  embed.querySelector('.discord-embed-preview__title').hidden = !title;
  embed.querySelector('.discord-embed-preview__body').textContent = description;
  embed.querySelector('.discord-embed-preview__body').hidden = !description;
  return preview;
}
