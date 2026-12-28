// What a trigger is limited to: `RoleFilterField.svelte`, `ChannelFilterField.svelte`,
// `MemberDaysField.svelte` and `ReactionFilterFields.svelte`.
// A control calls `onChange(value, quiet)`: `quiet` while one types, so that the
// editor keeps the field (and its caret) instead of drawing everything again.
import { MAX_MEMBER_DAYS, parseMessageFilter } from '../workflow_format/catalog.js';
import { bare, editing, el, fill, icon, text } from '../dom.js';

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
