// The settings of a block, typed on its card or in the side panel.
import { asChannels } from 'kotbo/server-channels';
import { bare, editing, el, fill, icon, text } from '../dom.js';
import { channelFilterField, roleFilterField } from '../fields/filter_fields.js';

export function addConfigFields(editor) {
  function setConfig(nodeId, key, value, quiet = false) {
    editor.nodes = editor.nodes.map((node) => (node.id === nodeId ? { ...node, config: { ...node.config, [key]: value } } : node));
    editor.revalidate({ quiet });
  }

  /** `ChannelSelect.svelte`. The card offers no empty choice, the side panel does. */
  function channelSelect({ id, value, compact, onPick }) {
    const select = el('select', {
      id,
      class: compact ? 'input input--sm wf-node__input' : 'input input--sm',
      'data-channel-list': true,
      'aria-label': compact ? text.wfn_pick_channel : text.lg_select_channel_ph,
    },
    el('option', { value: '', disabled: compact }, compact ? text.wfn_pick_channel : '-'),
    editing.channels.map((choice) => el('option', { value: choice.id }, `#${bare(choice.name)}`)));
    const picked = String(value ?? '');
    // Gone from Discord: said so rather than shown as nothing picked.
    if (/^\d{17,20}$/.test(picked) && !editing.channels.some((choice) => choice.id === picked)) {
      select.append(el('option', { value: picked }, picked));
    }
    select.value = picked;
    select.addEventListener('change', () => onPick(select.value));
    asChannels(select).then(editor.drawEdgesSoon);
    return select;
  }

  /** A config field, on the card (`compact`) or in the side panel. */
  function configField(node, field, idPrefix, compact) {
    const value = node.config?.[field.key];
    const id = `${idPrefix}-${node.id}-${field.key}`;
    const set = (next, quiet) => setConfig(node.id, field.key, next, quiet);
    const small = compact ? 'input input--sm wf-node__input' : 'input input--sm';
    const onSelect = (select) => {
      select.addEventListener('change', () => set(select.value));
      return select;
    };
    if (field.type === 'channel') return channelSelect({ id, value, compact, onPick: (next) => set(next) });
    if (field.type === 'role') {
      const select = el('select', { id, class: small },
        el('option', { value: '' }, compact ? text.wfn_pick_role : '-'),
        editing.roles.map((choice) => el('option', { value: choice.id }, `@${bare(choice.name)}`)));
      select.value = String(value ?? '');
      return onSelect(select);
    }
    if (field.type === 'channels') return channelFilterField({ compact, value, onChange: (ids) => set(ids) });
    if (field.type === 'roles') return roleFilterField({ compact, value, onChange: (ids) => set(ids) });
    if (field.type === 'select') {
      const select = el('select', { id, class: small }, (field.options ?? []).map((option) => el('option', { value: option.value }, option.label)));
      select.value = String(value ?? field.defaultValue ?? '');
      return onSelect(select);
    }
    if (field.type === 'number') {
      const input = el('input', { id, type: 'number', class: small, min: field.min, max: field.max, value: Number(value ?? field.defaultValue ?? 0) });
      input.addEventListener('input', () => set(Number(input.value), true));
      input.addEventListener('change', () => set(Number(input.value)));
      return input;
    }
    if (field.type === 'boolean') {
      const box = el('input', { id, type: 'checkbox', class: 'wf-check', checked: Boolean(value ?? (compact ? field.defaultValue : false) ?? false) });
      box.addEventListener('change', () => set(box.checked));
      return compact ? el('label', { class: 'wf-node__check' }, box, el('span', {}, field.label)) : box;
    }
    if (field.type === 'cases') {
      const cases = Array.isArray(value) ? value : [];
      return el('div', { class: 'wf-cases' },
        cases.map((entry, index) => {
          const input = el('input', { class: 'input input--sm', 'aria-label': fill(text.wf_case_value, { n: index + 1 }), value: entry });
          const write = (quiet) => {
            const next = [...cases];
            next[index] = input.value;
            set(next, quiet);
          };
          input.addEventListener('input', () => write(true));
          input.addEventListener('change', () => write(false));
          return el('div', { class: 'wf-cases__row' }, input,
            el('button', { type: 'button', class: 'wf-icon-button wf-icon-button--danger', onclick: () => set(cases.filter((_, at) => at !== index)) }, icon('x', 11)));
        }),
        el('button', { type: 'button', class: 'wf-more', onclick: () => set([...cases, text.anx_delta_new]) }, text.wf_switch_add_case));
    }
    // The card draws only the kinds it knows; the panel, any other one as text,
    // except the slots of a « composed text », which its text decides.
    if (field.type === 'slots' || (compact && field.type !== 'text' && field.type !== 'textarea')) return null;
    const area = field.type === 'textarea';
    const input = el(area ? 'textarea' : 'input', {
      id,
      class: `${small}${area ? ' wf-node__area' : ''}`,
      rows: area ? (compact ? 2 : 3) : undefined,
      type: area ? undefined : 'text',
      placeholder: field.placeholder || (compact ? text.wfn_text_ph : undefined),
    });
    input.value = String(value ?? '');
    input.addEventListener('input', () => set(input.value, true));
    // A « composed text » takes its slots from its text: they show once typed.
    input.addEventListener('change', () => set(input.value));
    return input;
  }

  Object.assign(editor, { setConfig, channelSelect, configField });
}
