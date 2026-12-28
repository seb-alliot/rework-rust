// The progressive scales of the settings, as `Sanctions.svelte` edits them:
// a scale is a flat list of tiers, as the bot applies them; the editor shows the
// identical tiers that follow each other as one line « × N » (`scales/tiers.js`).
// Kept in the field `sanctionTables` of the settings.
import { asks, notices } from 'kotbo/notices';
import { onPart } from 'kotbo/page';
import { button, field, icon, made } from './scales/elements.js';
import { exportCsv, exportJson, exportSheet } from './scales/files.js';
import { labelsIn } from './scales/labels.js';
import { exportImage } from './scales/picture.js';
import {
  ACTIONS, DEFAULT_DURATION, MAX_REPEAT, UNITS, WITH_DURATION, actionPatch, durationUnit, durationValue, groupsOf, patch, remove, resize,
} from './scales/tiers.js';

function edit(root) {
  const form = root.closest('form');
  const kept = form.querySelector('[data-scales-saved]');
  const words = JSON.parse(root.dataset.words);
  const say = (key, values = {}) => Object.entries(values).reduce((text, [name, value]) => text.replaceAll(`{${name}}`, value), words[key] ?? key);
  const { summaryLabel, weightLabel } = labelsIn(say);
  let tables = JSON.parse(kept.value || '[]');
  let at = 0;
  let adding = false;

  function changed() {
    kept.value = JSON.stringify(tables);
    kept.dispatchEvent(new Event('change', { bubbles: true }));
    draw();
  }
  const setTiers = (tiers) => {
    tables[at].tiers = tiers;
    changed();
  };

  function list() {
    const side = made('div', { className: 'sc-scales__side' });
    const head = made('div', { className: 'sc-scales__side-head' }, made('span', { className: 'sc-quiet', textContent: say('sc_my_scales') }));
    if (!adding) head.append(button({ className: 'sc-link', textContent: say('sc_add'), onclick: () => { adding = true; draw(); root.querySelector('[data-new-scale]')?.focus(); } }));
    side.append(head);
    if (adding) {
      const name = field('input', { className: 'input input--sm', placeholder: say('sc_scale_name_ph') });
      name.dataset.newScale = '';
      name.setAttribute('aria-label', say('sc_scale_name_ph'));
      const add = () => {
        const wanted = name.value.trim();
        if (!wanted) return;
        if (tables.some((table) => table.name.toLowerCase() === wanted.toLowerCase())) return notices.error(say('sc_scale_exists'));
        tables.push({ id: '', name: wanted, tiers: [{ id: '', level: 1, action: 'WARN', durationSeconds: null, weight: 1, customReason: say('sc_auto_warn_reason', { name: wanted }) }] });
        adding = false;
        at = tables.length - 1;
        changed();
      };
      name.addEventListener('keydown', (event) => {
        if (event.key !== 'Enter') return;
        event.preventDefault();
        add();
      });
      side.append(made('div', { className: 'sc-scales__adder' }, name,
        button({ className: 'btn btn-primary btn-sm', textContent: say('sc_ok'), onclick: add }),
        button({ className: 'sc-link', textContent: say('common_cancel'), onclick: () => { adding = false; draw(); } })));
    }
    const items = made('div', { className: 'sc-scales__tables' });
    tables.forEach((table, index) => {
      const remover = button({ className: 'sc-scales__remove', title: say('sc_delete_table_q'), onclick: async (event) => {
        event.stopPropagation();
        if (!await asks(`${say('sc_delete_table_q')}\n${say('sc_delete_table_warn')}`, { tone: 'danger' })) return;
        tables.splice(index, 1);
        if (at >= tables.length) at = Math.max(0, tables.length - 1);
        changed();
      } }, icon('trash'));
      remover.setAttribute('aria-label', say('sc_delete_table_q'));
      const picker = button({ className: `sc-scales__table${index === at ? ' is-on' : ''}`, onclick: () => { at = index; draw(); } },
        made('span', { className: 'sc-scales__name', textContent: table.name }),
        made('span', { className: 'sc-scales__count', textContent: say('sc_tier_count', { count: table.tiers.length }) }));
      items.append(made('div', { className: 'sc-scales__entry' }, picker, remover));
    });
    side.append(items);
    return side;
  }

  function editor() {
    const main = made('div', { className: 'sc-scales__main stack' });
    const table = tables[at];
    if (!table) {
      main.append(made('div', { className: 'sc-scales__empty' }, icon('alert-triangle', 32), made('p', { className: 'sc-strong', textContent: say('sc_no_scales') }), made('p', { className: 'sc-quiet', textContent: say('sc_add_scale_hint') })));
      return main;
    }
    const name = field('input', { className: 'sc-scales__title', value: table.name });
    name.setAttribute('aria-label', say('sc_table_name'));
    name.addEventListener('change', () => { table.name = name.value; changed(); });
    const exports = made('div', { className: 'sc-scales__exports' }, made('span', { className: 'sc-quiet', textContent: say('sc_export_scale') }),
      button({ className: 'sc-scales__export', title: say('sc_export_image_title'), onclick: () => exportImage(table, say) }, icon('image', 16)),
      button({ className: 'sc-scales__export', title: say('sc_export_xlsx_title'), onclick: () => exportSheet(table, say) }, icon('file-spreadsheet', 16)),
      button({ className: 'sc-scales__export', title: say('sc_export_csv_title'), onclick: () => exportCsv(table, say) }, icon('file-text', 16)),
      button({ className: 'sc-scales__export', title: say('sc_export_json_title'), onclick: () => exportJson(table) }, icon('code', 16)));
    main.append(made('div', { className: 'sc-scales__top' }, made('div', { className: 'sc-scales__rename' }, name, made('span', { className: 'sc-quiet', textContent: say('sc_click_rename') })), exports));

    const groups = groupsOf(table.tiers);
    const body = made('tbody');
    for (const group of groups) {
      const { tier, start, count } = group;
      const repeat = field('input', { type: 'number', min: 1, max: MAX_REPEAT, value: count, className: 'input input--sm sc-scales__repeat' });
      repeat.setAttribute('aria-label', say('sc_tier_repeat'));
      repeat.addEventListener('change', () => setTiers(resize(table.tiers, start, count, Number(repeat.value))));
      const action = field('select', { className: `input input--sm sc-tier--${tier.action.toLowerCase()}` });
      for (const [value, key] of ACTIONS) action.append(made('option', { value, textContent: say(key), selected: value === tier.action }));
      action.addEventListener('change', () => setTiers(patch(table.tiers, start, count, actionPatch(tier, action.value))));
      let detail;
      if (WITH_DURATION.includes(tier.action)) {
        const value = durationValue(tier.durationSeconds);
        const unit = durationUnit(tier.durationSeconds);
        const amount = field('input', { type: 'number', min: 1, value, className: 'input input--sm sc-scales__amount' });
        const units = field('select', { className: 'input input--sm' });
        for (const [each, key] of [['m', 'sc_unit_minutes'], ['h', 'sc_unit_hours'], ['d', 'sc_unit_days']]) units.append(made('option', { value: each, textContent: say(key), selected: each === unit }));
        amount.addEventListener('change', () => setTiers(patch(table.tiers, start, count, { durationSeconds: Number(amount.value) * UNITS[unit] })));
        units.addEventListener('change', () => setTiers(patch(table.tiers, start, count, { durationSeconds: value * UNITS[units.value] })));
        detail = made('div', { className: 'sc-scales__duration' }, amount, units);
      } else if (tier.action === 'WARN') {
        detail = field('select', { className: 'input input--sm' });
        detail.setAttribute('aria-label', say('sc_tier_weight'));
        for (const weight of [0, 1, 2, 3]) detail.append(made('option', { value: weight, textContent: weightLabel(weight), selected: weight === tier.weight }));
        detail.addEventListener('change', () => setTiers(patch(table.tiers, start, count, { weight: Number(detail.value) })));
      } else {
        detail = made('div', { className: 'sc-scales__none', textContent: say('sc_not_applicable') });
      }
      const reason = field('input', { type: 'text', value: tier.customReason ?? '', placeholder: say('sc_reason_ph'), className: 'input input--sm' });
      reason.addEventListener('change', () => setTiers(patch(table.tiers, start, count, { customReason: reason.value })));
      const removes = table.tiers.length > count
        ? button({ className: 'sc-scales__remove', title: say('sc_delete_tier'), onclick: () => setTiers(remove(table.tiers, start, count)) }, icon('trash', 13))
        : null;
      const level = made('td', { className: 'sc-scales__level' },
        made('div', { textContent: count > 1 ? `T${start + 1}–T${start + count}` : `T${start + 1}` }),
        made('label', { className: 'sc-scales__times', title: say('sc_tier_repeat_hint') }, made('span', { textContent: '×' }), repeat));
      body.append(made('tr', {}, level, made('td', {}, action), made('td', {}, detail), made('td', {}, reason), made('td', { className: 'sc-scales__drop' }, removes)));
    }
    const insert = button({ className: 'sc-scales__insert', onclick: () => {
      const last = table.tiers[table.tiers.length - 1];
      const action = !last ? 'WARN' : last.action === 'WARN' ? 'TIMEOUT' : last.action === 'TIMEOUT' ? 'KICK' : 'BAN';
      const level = table.tiers.length + 1;
      setTiers([...table.tiers, { id: '', level, action, durationSeconds: last && action === 'TIMEOUT' ? DEFAULT_DURATION : null, weight: 1, customReason: say('sc_repeat_reason', { name: table.name, level }) }]);
    } }, icon('plus', 12), say('sc_insert_tier'));
    body.append(made('tr', { className: 'sc-scales__insert-row' }, made('td', { colSpan: 5 }, insert)));
    const head = made('tr', {}, ...['sc_col_tier', 'sc_col_action', 'sc_col_duration_weight', 'sc_col_custom_reason', ''].map((key) => made('th', { textContent: key ? say(key) : '' })));
    main.append(made('div', { className: 'sc-scales__grid' }, made('table', { className: 'sc-scales__table-grid' }, made('caption', { className: 'sr-only', textContent: table.name }), made('thead', {}, head), body)));

    if (groups.length) {
      const lines = groups.map((group) => made('li', { textContent: group.count > 1
        ? say('sc_summary_range', { from: group.start + 1, to: group.start + group.count, action: summaryLabel(group.tier) })
        : say('sc_summary_single', { n: group.start + 1, action: summaryLabel(group.tier) }) }));
      lines.push(made('li', { className: 'sc-quiet', textContent: say('sc_summary_after', { action: summaryLabel(groups[groups.length - 1].tier) }) }));
      main.append(made('div', { className: 'sc-scales__summary' }, made('p', { className: 'sc-quiet', textContent: say('sc_summary_title') }), made('ul', {}, ...lines)));
    }
    return main;
  }

  function draw() {
    const focused = document.activeElement;
    const wasInside = root.contains(focused);
    root.replaceChildren(list(), editor());
    if (wasInside && focused.dataset.newScale !== undefined) root.querySelector('[data-new-scale]')?.focus();
  }

  draw();
}

onPart('[data-scales]', edit);
