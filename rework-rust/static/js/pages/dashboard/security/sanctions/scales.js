// The progressive scales of the settings, as `Sanctions.svelte` edits them:
// a scale is a flat list of tiers, as the bot applies them; the editor shows the
// identical tiers that follow each other as one line « × N » (`tierGroups.ts`).
// Kept in the field `sanctionTables`, sent after the settings by `data-then`.
import { asks, notices } from 'kotbo/notices';
import { downloadSheet } from 'kotbo/xlsx';

const root = document.querySelector('[data-scales]');
const form = root?.closest('form');
const kept = form?.querySelector('[data-scales-saved]');

if (root && form && kept) {
  const words = JSON.parse(root.dataset.words);
  const say = (key, values = {}) => Object.entries(values).reduce((text, [name, value]) => text.replaceAll(`{${name}}`, value), words[key] ?? key);
  const MAX_REPEAT = 50;
  const DEFAULT_DURATION = 3600;
  const WITH_DURATION = ['TIMEOUT', 'TEMP_BAN'];
  const ACTIONS = [['WARN', 'sc_action_warn'], ['TIMEOUT', 'sc_action_timeout'], ['KICK', 'sc_action_kick'], ['TEMP_BAN', 'sc_action_temp_ban'], ['BAN', 'sc_action_ban'], ['SOFTBAN', 'sc_action_softban']];
  let tables = JSON.parse(kept.value || '[]');
  let at = 0;
  let adding = false;

  // ── The groups of tiers ──
  const sameTier = (a, b) => a.action === b.action && (a.durationSeconds ?? null) === (b.durationSeconds ?? null)
    && (a.action !== 'WARN' || a.weight === b.weight) && (a.customReason || '') === (b.customReason || '');
  function groupsOf(tiers) {
    const groups = [];
    tiers.forEach((tier, index) => {
      const last = groups[groups.length - 1];
      if (last && sameTier(last.tier, tier)) last.count += 1;
      else groups.push({ start: index, count: 1, tier });
    });
    return groups;
  }
  const renumber = (tiers) => tiers.map((tier, index) => ({ ...tier, level: index + 1 }));
  function resize(tiers, start, count, next) {
    const size = Math.min(MAX_REPEAT, Math.max(1, Math.round(next) || 1));
    const group = Array.from({ length: size }, (_, i) => (i < count ? tiers[start + i] : { ...tiers[start], id: '' }));
    return renumber([...tiers.slice(0, start), ...group, ...tiers.slice(start + count)]);
  }
  const patch = (tiers, start, count, change) => tiers.map((tier, index) => (index >= start && index < start + count ? { ...tier, ...change } : tier));
  const remove = (tiers, start, count) => renumber([...tiers.slice(0, start), ...tiers.slice(start + count)]);
  const actionPatch = (tier, action) => (WITH_DURATION.includes(action) && !tier.durationSeconds ? { action, durationSeconds: DEFAULT_DURATION } : { action });

  // ── Labels ──
  const weightLabel = (weight) => say(weight === 0 ? 'da_automod_warn_weight_0' : weight === 3 ? 'aegis_weight_3' : weight === 2 ? 'aegis_weight_2' : 'aegis_weight_1');
  function shortDuration(seconds) {
    if (!seconds) return say('sc_not_applicable');
    if (seconds < 60) return `${seconds}s`;
    const minutes = Math.floor(seconds / 60);
    if (minutes < 60) return `${minutes}m`;
    const hours = Math.floor(minutes / 60);
    if (hours < 24) return `${hours}h`;
    return say('home_short_days', { n: Math.floor(hours / 24) });
  }
  const typeLabel = (tier) => (tier.weight === 0 ? say('fmt_type_reminder') : say('fmt_type_warn'));
  function summaryLabel(tier) {
    const base = tier.action === 'WARN' ? typeLabel(tier) : say(ACTIONS.find(([action]) => action === tier.action)?.[1] ?? tier.action);
    return WITH_DURATION.includes(tier.action) && tier.durationSeconds ? `${base} ${shortDuration(tier.durationSeconds)}` : base;
  }
  const durationValue = (seconds) => (!seconds ? 1 : seconds % 86400 === 0 ? seconds / 86400 : seconds % 3600 === 0 ? seconds / 3600 : seconds % 60 === 0 ? seconds / 60 : seconds);
  const durationUnit = (seconds) => (!seconds ? 'h' : seconds % 86400 === 0 ? 'd' : seconds % 3600 === 0 ? 'h' : 'm');
  const UNITS = { m: 60, h: 3600, d: 86400 };

  // ── Drawing ──
  const made = (tag, props = {}, ...children) => {
    const element = Object.assign(document.createElement(tag), props);
    element.append(...children.filter((child) => child !== null && child !== undefined));
    return element;
  };
  const sprite = document.querySelector('svg.icon use')?.getAttribute('href')?.split('#')[0] ?? '';
  const icon = (name, size = 14) => {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('class', 'icon');
    svg.setAttribute('width', size);
    svg.setAttribute('height', size);
    svg.setAttribute('aria-hidden', 'true');
    const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
    use.setAttribute('href', `${sprite}#${name}`);
    svg.append(use);
    return svg;
  };
  const button = (props, ...children) => made('button', { type: 'button', ...props }, ...children);
  // The editor's fields are never sent themselves: the list is.
  const field = (tag, props) => {
    const element = made(tag, props);
    element.dataset.unsent = '';
    return element;
  };

  function changed() {
    kept.value = JSON.stringify(tables);
    form.dataset.thenBody = kept.value;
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
      button({ className: 'sc-scales__export', title: say('sc_export_image_title'), onclick: () => exportImage(table) }, icon('image', 16)),
      button({ className: 'sc-scales__export', title: say('sc_export_xlsx_title'), onclick: () => exportSheet(table) }, icon('file-spreadsheet', 16)),
      button({ className: 'sc-scales__export', title: say('sc_export_csv_title'), onclick: () => exportCsv(table) }, icon('file-text', 16)),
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

  // ── Exports ──
  const fileName = (table) => `kotbo_tableau_${table.name.toLowerCase()}`;
  function save(blob, name) {
    const link = Object.assign(document.createElement('a'), { href: URL.createObjectURL(blob), download: name });
    document.body.append(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  }
  function exportSheet(table) {
    const rows = table.tiers.map((tier) => ({
      [say('sc_xlsx_table')]: table.name,
      [say('sc_xlsx_tier')]: `T${tier.level}`,
      [say('sc_xlsx_action')]: tier.action,
      [say('sc_xlsx_duration')]: tier.durationSeconds || 'N/A',
      [say('sc_xlsx_custom_reason')]: tier.customReason || '',
    }));
    downloadSheet(fileName(table), `${say('sc_xlsx_table')} ${table.name}`, rows);
  }
  function exportCsv(table) {
    const quoted = (value) => `"${String(value).replace(/"/g, '""')}"`;
    const rows = [['sc_xlsx_table', 'sc_xlsx_tier', 'sc_xlsx_action', 'sc_xlsx_duration', 'sc_xlsx_custom_reason'].map(say).join(',')];
    for (const tier of table.tiers) rows.push([table.name, `T${tier.level}`, tier.action, tier.durationSeconds || '', tier.customReason || ''].map(quoted).join(','));
    save(new Blob([`\uFEFF${rows.join('\n')}`], { type: 'text/csv;charset=utf-8;' }), `${fileName(table)}.csv`);
  }
  const exportJson = (table) => save(new Blob([JSON.stringify(table, null, 2)], { type: 'text/json;charset=utf-8' }), `${fileName(table)}.json`);
  function exportImage(table) {
    const width = 600;
    const height = 140 + table.tiers.length * 110 + 60;
    const scale = window.devicePixelRatio || 2;
    const canvas = Object.assign(document.createElement('canvas'), { width: width * scale, height: height * scale });
    const ctx = canvas.getContext('2d');
    ctx.scale(scale, scale);
    const background = ctx.createLinearGradient(0, 0, width, height);
    background.addColorStop(0, '#0a192f');
    background.addColorStop(0.5, '#020c1b');
    background.addColorStop(1, '#001a33');
    ctx.fillStyle = background;
    ctx.fillRect(0, 0, width, height);
    for (const [x0, y0, r0, x1, y1, r1, color] of [[100, 100, 50, 200, 200, 500, '79, 70, 229, 0.25'], [width - 100, height - 100, 50, width - 200, height - 200, 400, '0, 229, 255, 0.2']]) {
      const glow = ctx.createRadialGradient(x0, y0, r0, x1, y1, r1);
      glow.addColorStop(0, `rgba(${color})`);
      glow.addColorStop(1, `rgba(${color.replace(/[\d.]+$/, '0')})`);
      ctx.fillStyle = glow;
      ctx.fillRect(0, 0, width, height);
    }
    const font = 'system-ui, -apple-system, sans-serif';
    ctx.font = `bold 32px ${font}`;
    ctx.fillStyle = '#ffffff';
    ctx.fillText(table.name, 40, 65);
    ctx.font = `900 10px ${font}`;
    ctx.fillStyle = '#00E5FF';
    ctx.fillText(say('sc_canvas_title'), 40, 95);
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.08)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(40, 115);
    ctx.lineTo(width - 40, 115);
    ctx.stroke();
    let y = 140;
    table.tiers.forEach((tier, index) => {
      const [cardX, cardW, cardH] = [40, width - 80, 80];
      ctx.fillStyle = 'rgba(15, 23, 42, 0.6)';
      ctx.beginPath();
      ctx.roundRect(cardX, y, cardW, cardH, 16);
      ctx.fill();
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.05)';
      ctx.stroke();
      const [fill, color, stroke] = tier.action === 'WARN' ? ['rgba(245, 158, 11, 0.1)', '#fbbf24', 'rgba(245, 158, 11, 0.3)']
        : tier.action === 'TIMEOUT' ? ['rgba(59, 130, 246, 0.1)', '#60a5fa', 'rgba(59, 130, 246, 0.3)']
          : ['KICK', 'BAN', 'TEMP_BAN', 'SOFTBAN'].includes(tier.action) ? ['rgba(239, 68, 68, 0.1)', '#f87171', 'rgba(239, 68, 68, 0.3)']
            : ['rgba(79, 70, 229, 0.2)', '#818cf8', 'rgba(79, 70, 229, 0.4)'];
      ctx.fillStyle = fill;
      ctx.beginPath();
      ctx.roundRect(cardX + 20, y + 20, 40, 40, 10);
      ctx.fill();
      ctx.strokeStyle = stroke;
      ctx.stroke();
      ctx.font = `bold 16px ${font}`;
      ctx.fillStyle = color;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(`T${tier.level}`, cardX + 40, y + 40);
      ctx.textAlign = 'left';
      ctx.textBaseline = 'top';
      ctx.fillStyle = '#ffffff';
      const label = tier.action === 'WARN' ? (tier.weight === 0 ? say('fmt_type_reminder') : `${say('sc_action_warn')} (${weightLabel(tier.weight)})`)
        : tier.action === 'TIMEOUT' ? `TIMEOUT (${shortDuration(tier.durationSeconds)})`
          : tier.action === 'TEMP_BAN' ? say('sc_action_temp_ban', { d: shortDuration(tier.durationSeconds) })
            : tier.action === 'KICK' ? say('sc_action_kick') : tier.action === 'BAN' ? say('sc_action_ban') : tier.action;
      ctx.fillText(label, cardX + 80, y + 20);
      ctx.font = `13px ${font}`;
      ctx.fillStyle = 'rgba(255, 255, 255, 0.5)';
      ctx.fillText(tier.customReason || say('sc_default_reason'), cardX + 80, y + 45);
      if (index < table.tiers.length - 1) {
        ctx.strokeStyle = 'rgba(0, 229, 255, 0.3)';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.setLineDash([4, 4]);
        ctx.moveTo(width / 2, y + cardH);
        ctx.lineTo(width / 2, y + cardH + 30);
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.lineWidth = 1;
        ctx.fillStyle = 'rgba(0, 229, 255, 0.6)';
        ctx.beginPath();
        ctx.moveTo(width / 2 - 5, y + cardH + 25);
        ctx.lineTo(width / 2 + 5, y + cardH + 25);
        ctx.lineTo(width / 2, y + cardH + 30);
        ctx.fill();
      }
      y += 110;
    });
    ctx.font = `bold 11px ${font}`;
    ctx.fillStyle = 'rgba(255, 255, 255, 0.2)';
    ctx.textAlign = 'center';
    ctx.fillText(say('sc_canvas_footer'), width / 2, height - 35);
    canvas.toBlob((blob) => blob && save(blob, `${fileName(table)}.png`));
  }

  // The settings are written first, without the scales: `data-then` sends them.
  form.dataset.thenBody = kept.value;
  form.addEventListener('kotbo:write', ({ detail }) => {
    for (const body of detail.bodies) delete body.sanctionTables;
  });
  draw();
}
