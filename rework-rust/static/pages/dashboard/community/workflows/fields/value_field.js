// A hole of a sentence of the editor, as `ValueField.svelte`.
// A control calls `onChange(value, quiet)`: `quiet` while one types, so that the
// editor keeps the field (and its caret) instead of drawing everything again.
import { drawnHelp } from 'kotbo/ai-help';
import { tokensOfType } from '../workflow_format/library.js';
import { bare, editing, el, icon, text } from '../dom.js';
import { roleFilterField } from './filter_fields.js';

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

/** `ValueField.svelte`: the control follows the kind of the field. `ai`: a text the AI can help to write. */
export function valueField({ kind, value, triggerType, placeholder = '', label = '', optional = false, ai = false, onChange }) {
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
      ai && drawnHelp('auto_response', {
        reads: () => input.value,
        // The field holds one line.
        uses: (draft) => onChange({ from: 'text', template: draft.replace(/\s*\n+\s*/g, ' ') }),
      }),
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
