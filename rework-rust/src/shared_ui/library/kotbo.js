// Comportements des composants Tera. Délégation sur `document` : compatible avec du HTML injecté après coup.
(() => {
  const opened = [];
  const focusable = 'a[href], button:not([disabled]), input:not([type="hidden"]):not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

  function open(modal, trigger) {
    if (!modal || !modal.hidden) return;
    modal.hidden = false;
    opened.push({ modal, trigger });
    document.body.style.overflow = 'hidden';
    modal.querySelector('[role="dialog"]').focus();
  }

  function close() {
    const top = opened.pop();
    if (!top) return;
    top.modal.hidden = true;
    if (!opened.length) document.body.style.overflow = '';
    top.trigger?.focus();
  }

  function selectTab(tab) {
    for (const other of tab.parentElement.querySelectorAll('[role="tab"]')) {
      const selected = other === tab;
      other.setAttribute('aria-selected', selected);
      other.tabIndex = selected ? 0 : -1;
      other.classList.toggle('kotbo-active', selected);
      const panel = document.getElementById(other.getAttribute('aria-controls'));
      if (panel) panel.hidden = !selected;
    }
  }

  document.addEventListener('click', (event) => {
    const target = event.target;
    const opener = target.closest('[data-kotbo-open]');
    if (opener) return open(document.getElementById(opener.dataset.kotboOpen), opener);
    if (target.closest('[data-kotbo-close]')) return close();

    const tab = target.closest('[data-kotbo-tabs] [role="tab"]');
    if (tab) return selectTab(tab);

    const toggle = target.closest('[data-kotbo-toggle]');
    if (toggle) {
      const checked = toggle.getAttribute('aria-checked') !== 'true';
      toggle.setAttribute('aria-checked', checked);
      toggle.classList.toggle('kotbo-switch--checked', checked);
      const input = toggle.nextElementSibling;
      if (input?.type === 'hidden') {
        input.value = checked;
        input.dispatchEvent(new Event('change', { bubbles: true }));
      }
      return;
    }
  });

  document.addEventListener('keydown', (event) => {
    const tab = event.target.closest?.('[data-kotbo-tabs] [role="tab"]');
    if (tab && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) {
      const tabs = [...tab.parentElement.querySelectorAll('[role="tab"]')];
      const next = tabs[(tabs.indexOf(tab) + (event.key === 'ArrowRight' ? 1 : -1) + tabs.length) % tabs.length];
      next.focus();
      return selectTab(next);
    }
    const top = opened.at(-1);
    if (!top) return;
    if (event.key === 'Escape') return close();
    if (event.key !== 'Tab') return;
    const items = [...top.modal.querySelectorAll(focusable)];
    const edge = event.shiftKey ? items[0] : items.at(-1);
    if (document.activeElement === edge || !top.modal.contains(document.activeElement)) {
      event.preventDefault();
      (event.shiftKey ? items.at(-1) : items[0])?.focus();
    }
  });
})();

// Composants de formulaire : délégation sur `document`, et initialisation automatique du HTML injecté.
;(() => {
  const clamp = (n, lo, hi) => Math.min(hi, Math.max(lo, n));
  const capitalize = (s) => s.charAt(0).toUpperCase() + s.slice(1);
  const pad = (n) => String(n).padStart(2, '0');
  const emit = (node, type) => node.dispatchEvent(new Event(type, { bubbles: true }));
  const custom = (node, type, detail) => node.dispatchEvent(new CustomEvent(type, { bubbles: true, cancelable: true, detail }));
  const show = (node, visible) => { node.style.display = visible ? '' : 'none'; };
  const reduced = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  /** Construit un élément ; le texte passe toujours par des nœuds texte, jamais par innerHTML. */
  function h(tag, props = {}, ...children) {
    const node = document.createElement(tag);
    for (const [key, value] of Object.entries(props)) {
      if (value === null || value === undefined || value === false) continue;
      if (key.startsWith('on')) node.addEventListener(key.slice(2), value);
      else node.setAttribute(key, value === true ? '' : value);
    }
    if (tag === 'button' && !props.type) node.type = 'button';
    node.append(...children.flat().filter((c) => c !== null && c !== undefined && c !== false));
    return node;
  }

  const iconFrom = (root, name) => {
    const template = root.querySelector('template').content;
    const source = template.querySelector(`[data-kotbo-icon="${CSS.escape(name)}"]`) ?? template.querySelector('[data-kotbo-icon="default"]');
    return source.firstElementChild.cloneNode(true);
  };

  /* Dates locales */
  const startOfDay = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const addDays = (d, n) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
  const isSameDay = (a, b) => !!a && !!b && startOfDay(a).getTime() === startOfDay(b).getTime();
  const isoDay = (d) => (d ? `${String(d.getFullYear()).padStart(4, '0')}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}` : '');
  function parseDate(value) {
    if (!value) return null;
    // `new Date('AAAA-MM-JJ')` donnerait minuit UTC, soit la veille à l'ouest de Greenwich.
    const day = /^(\d{4})-(\d\d)-(\d\d)$/.exec(value);
    const date = day ? new Date(+day[1], +day[2] - 1, +day[3]) : new Date(value);
    return Number.isNaN(date.getTime()) ? null : date;
  }

  /* ── Segmented et FilterPills ─────────────────────────── */

  function setChoice(root, value, silent) {
    const input = root.querySelector('input[type="hidden"]');
    const buttons = [...root.querySelectorAll('[data-kotbo-value]')];
    const found = buttons.some((b) => b.dataset.kotboValue === value);
    buttons.forEach((button, index) => {
      const on = button.dataset.kotboValue === value;
      if (button.getAttribute('role') === 'radio') {
        button.setAttribute('aria-checked', on);
        button.tabIndex = on || (!found && index === 0) ? 0 : -1;
      } else {
        button.setAttribute('aria-pressed', on);
      }
    });
    if (input.value === value) return;
    input.value = value;
    if (!silent) {
      emit(input, 'input');
      emit(input, 'change');
    }
  }

  /* ── SearchableSelect ─────────────────────────────────── */

  const normalize = (text) => (text || '').toLowerCase().normalize('NFD').replace(/\p{Diacritic}/gu, '');

  function ss(root) {
    return {
      root,
      input: root.querySelector('.kotbo-sselect__input'),
      menu: root.querySelector('.kotbo-sselect__menu'),
      value: root.querySelector('input[type="hidden"]'),
      options: [...root.querySelectorAll('.kotbo-sselect__option')],
      create: root.querySelector('.kotbo-sselect__create'),
      clear: root.querySelector('.kotbo-sselect__clear'),
    };
  }
  const ssOpen = (s) => s.menu.matches(':popover-open');
  const ssName = (option) => option.querySelector('.kotbo-sselect__opt-name').textContent;
  const ssSelected = (s) => s.options.find((o) => o.dataset.kotboValue === s.value.value);
  const ssVisible = (s) => s.options.filter((o) => o.style.display !== 'none');

  function ssHighlight(s, index) {
    const visible = ssVisible(s);
    const active = visible[clamp(index, 0, Math.max(0, visible.length - 1))];
    for (const option of s.options) {
      option.classList.toggle('kotbo-sselect__option--active', option === active);
      option.setAttribute('aria-selected', option === active);
    }
    if (active && ssOpen(s)) {
      s.input.setAttribute('aria-activedescendant', active.id);
      active.scrollIntoView({ block: 'nearest' });
    } else s.input.removeAttribute('aria-activedescendant');
  }

  function ssFilter(s) {
    const selected = ssSelected(s);
    const query = selected && s.input.value === ssName(selected) ? '' : s.input.value;
    const needle = normalize(query);
    const seen = new Set();
    for (const option of s.options) {
      const id = option.dataset.kotboValue;
      const match = !seen.has(id) && (normalize(ssName(option)).includes(needle) || id.includes(query));
      seen.add(id);
      show(option, match);
    }
    const none = ssVisible(s).length === 0;
    const creatable = !!s.create && none && s.input.value.trim() !== '';
    if (s.create) {
      show(s.create, creatable);
      s.create.querySelector('.kotbo-sselect__opt-name').textContent = s.create.dataset.kotboLabel.replace('{name}', s.input.value.trim());
    }
    show(s.root.querySelector('.kotbo-sselect__empty'), none && !creatable);
    ssHighlight(s, 0);
  }

  function ssPlace(s) {
    const rect = s.input.getBoundingClientRect();
    const below = window.innerHeight - rect.bottom - 8;
    const above = rect.top - 8;
    const up = below < 180 && above > below;
    Object.assign(s.menu.style, {
      position: 'fixed', margin: '0', right: 'auto', boxSizing: 'border-box',
      left: `${rect.left}px`, width: `${rect.width}px`,
      maxHeight: `${Math.max(120, Math.min(224, up ? above : below))}px`,
      top: up ? 'auto' : `${rect.bottom + 8}px`,
      bottom: up ? `${window.innerHeight - rect.top + 8}px` : 'auto',
    });
  }

  function ssShow(s) {
    if (s.input.disabled || ssOpen(s)) return;
    s.menu.showPopover();
    s.input.setAttribute('aria-expanded', 'true');
    ssPlace(s);
    ssFilter(s);
  }

  function ssSync(s) {
    const selected = ssSelected(s);
    if (selected) s.input.value = ssName(selected);
    else if (!s.value.value) s.input.value = '';
    const adorn = s.root.querySelector('.kotbo-sselect__adorn');
    const mark = selected?.querySelector('.kotbo-sselect__opt-icon svg, .kotbo-sselect__dot');
    adorn.replaceChildren(...(mark ? [mark.cloneNode(true)] : []));
    show(adorn, !!mark);
    s.input.classList.toggle('kotbo-sselect__input--adorned', !!mark);
    ssClearable(s);
  }

  function ssClearable(s) {
    if (!s.clear) return;
    const on = s.input.value !== '';
    show(s.clear, on);
    s.input.classList.toggle('kotbo-sselect__input--clearable', on);
  }

  function ssClose(s) {
    if (ssOpen(s)) s.menu.hidePopover();
    s.input.setAttribute('aria-expanded', 'false');
    s.input.removeAttribute('aria-activedescendant');
    ssSync(s);
  }

  function ssSet(s, value, silent) {
    const changed = s.value.value !== value;
    s.value.value = value;
    if (!value) s.input.value = '';
    ssClose(s);
    if (changed && !silent) {
      emit(s.value, 'input');
      emit(s.value, 'change');
    }
  }

  function ssAdd(s, option) {
    const id = String(option.id);
    if (!s.options.some((o) => o.dataset.kotboValue === id)) {
      const node = h('button', { role: 'option', id: `${s.menu.id}-new-${s.options.length}`, tabindex: '-1', class: 'kotbo-sselect__option', 'data-kotbo-value': id },
        h('span', { class: 'kotbo-sselect__opt-lead' }, h('span', { class: 'kotbo-sselect__opt-name' }, option.name)),
        s.root.querySelector('.kotbo-sselect__opt-id') && h('span', { class: 'kotbo-sselect__opt-id' }, id));
      s.menu.append(node);
      s.options.push(node);
    }
    ssSet(s, id);
  }

  function ssCreate(s) {
    if (s.create.disabled) return;
    s.create.disabled = true;
    const done = (option) => {
      s.create.disabled = false;
      if (option) ssAdd(ss(s.root), option);
    };
    custom(s.root, 'kotbo:create', { name: s.input.value.trim(), done });
  }

  function ssKey(s, event) {
    const visible = ssVisible(s);
    const index = visible.findIndex((o) => o.classList.contains('kotbo-sselect__option--active'));
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      if (!ssOpen(s)) return ssShow(s);
      ssHighlight(s, index + (event.key === 'ArrowDown' ? 1 : -1));
    } else if (event.key === 'Enter') {
      event.preventDefault();
      if (!ssOpen(s)) return;
      if (visible[index]) ssSet(s, visible[index].dataset.kotboValue);
      else if (s.create && s.create.style.display !== 'none') ssCreate(s);
    } else if (event.key === 'Escape' && ssOpen(s)) {
      event.preventDefault();
      event.stopPropagation();
      ssClose(s);
    }
  }

  /* ── MultiSelect ──────────────────────────────────────── */

  function ms(root) {
    return {
      root,
      box: root.querySelector('.kotbo-mselect__box'),
      input: root.querySelector('.kotbo-mselect__input'),
      list: root.querySelector('.kotbo-mselect__listbox'),
      empty: root.querySelector('.kotbo-mselect__empty'),
      options: [...root.querySelectorAll('.kotbo-mselect__option')],
      store: root.querySelector('[data-kotbo-inputs]'),
    };
  }
  const msValues = (m) => [...m.store.children].map((i) => i.value);
  const msVisible = (m) => m.options.filter((o) => o.style.display !== 'none');
  const msOpen = (m) => m.box.classList.contains('kotbo-mselect__box--open');
  const msActive = (m) => msVisible(m).findIndex((o) => o.classList.contains('kotbo-mselect__option--active'));

  function msHighlight(m, index) {
    const active = msVisible(m)[index];
    for (const option of m.options) {
      option.classList.toggle('kotbo-mselect__option--active', option === active);
      option.setAttribute('aria-selected', option === active);
    }
    if (active) {
      m.input.setAttribute('aria-activedescendant', active.id);
      active.scrollIntoView({ block: 'nearest' });
    } else m.input.removeAttribute('aria-activedescendant');
  }

  function msRefresh(m, open = msOpen(m)) {
    const values = new Set(msValues(m));
    const needle = normalize(m.input.value);
    const seen = new Set();
    for (const option of m.options) {
      const id = option.dataset.kotboValue;
      show(option, !seen.has(id) && !values.has(id) && normalize(option.firstElementChild.textContent).includes(needle));
      seen.add(id);
    }
    const count = msVisible(m).length;
    m.box.classList.toggle('kotbo-mselect__box--open', open);
    show(m.list, open && count > 0);
    show(m.empty, open && count === 0);
    m.empty.textContent = m.input.value ? m.empty.dataset.kotboNone.replace('{query}', () => m.input.value) : m.empty.dataset.kotboAll;
    m.input.setAttribute('aria-expanded', open && count > 0);
    msHighlight(m, open ? Math.min(msActive(m), count - 1) : -1);
  }

  function msSet(m, values, silent) {
    const changed = JSON.stringify(values) !== JSON.stringify(msValues(m));
    m.store.replaceChildren(...values.map((v) => h('input', { type: 'hidden', name: m.root.dataset.kotboName, value: v })));
    for (const pill of m.box.querySelectorAll('.kotbo-mselect__pill')) pill.remove();
    const done = new Set();
    for (const option of m.options) {
      const id = option.dataset.kotboValue;
      if (done.has(id) || !values.includes(id)) continue;
      done.add(id);
      const name = option.firstElementChild.textContent;
      const pill = m.root.querySelector('template').content.firstElementChild.cloneNode(true);
      pill.dataset.kotboValue = id;
      pill.prepend(name);
      pill.querySelector('button').setAttribute('aria-label', m.root.dataset.kotboRemove.replace('{name}', () => name));
      m.input.before(pill);
    }
    msRefresh(m);
    if (changed && !silent) {
      emit(m.root, 'input');
      emit(m.root, 'change');
    }
  }

  function msToggle(m, id) {
    const values = msValues(m);
    m.input.value = '';
    msSet(m, values.includes(id) ? values.filter((v) => v !== id) : [...values, id]);
    m.input.focus();
  }

  function msKey(m, event) {
    if (event.key === 'Backspace' && !m.input.value && msValues(m).length) {
      msSet(m, msValues(m).slice(0, -1));
    } else if (event.key === 'ArrowDown') {
      event.preventDefault();
      msRefresh(m, true);
      msHighlight(m, Math.min(msActive(m) + 1, msVisible(m).length - 1));
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      msHighlight(m, Math.max(msActive(m) - 1, 0));
    } else if (event.key === 'Enter') {
      event.preventDefault();
      const active = msOpen(m) && msVisible(m)[msActive(m)];
      if (active) msToggle(m, active.dataset.kotboValue);
    } else if (event.key === 'Escape' && msOpen(m)) {
      event.preventDefault();
      event.stopPropagation();
      msRefresh(m, false);
    }
  }

  /* ── Couleur ──────────────────────────────────────────── */

  function normalizeHex(input) {
    if (!input) return null;
    let c = input.trim().replace(/^#/, '');
    if (/^[0-9a-f]{3}$/i.test(c)) c = [...c].map((x) => x + x).join('');
    return /^[0-9a-f]{6}$/i.test(c) ? `#${c.toLowerCase()}` : null;
  }

  function hexToHsv(hex) {
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
    const max = Math.max(r, g, b);
    const d = max - Math.min(r, g, b);
    let hue = 0;
    if (d) {
      if (max === r) hue = ((g - b) / d) % 6;
      else if (max === g) hue = (b - r) / d + 2;
      else hue = (r - g) / d + 4;
      hue = (hue * 60 + 360) % 360;
    }
    return { h: hue, s: max ? d / max : 0, v: max };
  }

  function hsvToHex({ h: hue, s, v }) {
    const f = (n) => {
      const k = (n + hue / 60) % 6;
      return v - v * s * Math.max(0, Math.min(k, 4 - k, 1));
    };
    return '#' + [f(5), f(3), f(1)].map((x) => Math.round(x * 255).toString(16).padStart(2, '0')).join('');
  }

  const colorState = new WeakMap(); // modale -> { text, hsv, owner }

  function colorPaint(modal) {
    const { text, hsv } = colorState.get(modal);
    const hex = normalizeHex(text);
    const find = (s) => modal.querySelector(s);
    find('.kotbo-color-preview').style.backgroundColor = hex ?? 'transparent';
    find('.kotbo-color-preview__hex').textContent = text;
    const area = find('.kotbo-color-pad');
    area.style.backgroundColor = hsvToHex({ h: hsv.h, s: 1, v: 1 });
    area.setAttribute('aria-valuenow', Math.round(hsv.s * 100));
    area.setAttribute('aria-valuetext', `${Math.round(hsv.s * 100)} % / ${Math.round(hsv.v * 100)} %`);
    Object.assign(find('.kotbo-color-pad__thumb').style, { left: `${hsv.s * 100}%`, top: `${(1 - hsv.v) * 100}%`, backgroundColor: hex ?? 'transparent' });
    find('.kotbo-color-hue').value = Math.round(hsv.h);
    const field = find('.kotbo-color-hex-input');
    if (field.value !== text) field.value = text;
    field.setAttribute('aria-invalid', !hex);
    find('[data-kotbo-color-apply]').disabled = !hex;
    for (const swatch of modal.querySelectorAll('.kotbo-color-swatch')) {
      swatch.classList.toggle('kotbo-color-swatch--active', swatch.dataset.kotboValue.toLowerCase() === text.toLowerCase());
    }
  }

  function colorFromHex(modal, text) {
    const state = colorState.get(modal);
    state.text = text;
    const n = normalizeHex(text);
    if (n) {
      const next = hexToHsv(n);
      // Un gris n'a pas de teinte : on garde celle du curseur plutôt que de la remettre à 0.
      state.hsv = next.s === 0 || next.v === 0 ? { ...next, h: state.hsv.h } : next;
    }
    colorPaint(modal);
  }

  function colorFromHsv(modal, hsv) {
    Object.assign(colorState.get(modal), { hsv, text: hsvToHex(hsv) });
    colorPaint(modal);
  }

  function colorOpen(root) {
    const modal = document.getElementById(root.querySelector('[data-kotbo-open]').dataset.kotboOpen);
    colorState.set(modal, { text: '', hsv: { h: 235, s: 0.64, v: 0.95 }, owner: root });
    colorFromHex(modal, normalizeHex(root.querySelector('input[type="hidden"]').value) ?? '#5865f2');
    show(modal.querySelector('.kotbo-color-eyedropper'), 'EyeDropper' in window);
    // Sortie vers <body>, comme le portail Svelte : un ancêtre animé ou rogné enfermerait la modale.
    if (modal.parentElement !== document.body) {
      document.body.append(modal);
      new MutationObserver((_, observer) => {
        if (!modal.hidden) return;
        observer.disconnect();
        if (root.isConnected) root.append(modal);
        else modal.remove();
      }).observe(modal, { attributes: true, attributeFilter: ['hidden'] });
    }
  }

  function colorSet(root, value, silent) {
    const input = root.querySelector('input[type="hidden"]');
    const changed = input.value !== value;
    input.value = value;
    root.querySelector('.kotbo-color-trigger__swatch').style.backgroundColor = normalizeHex(value) ?? 'transparent';
    const text = root.querySelector('.kotbo-color-trigger__val');
    if (text) text.textContent = value || root.dataset.kotboNone;
    if (changed && !silent) {
      emit(input, 'input');
      emit(input, 'change');
    }
  }

  function padMove(area, event) {
    const modal = area.closest('[data-kotbo-color-modal]');
    const r = area.getBoundingClientRect();
    colorFromHsv(modal, { ...colorState.get(modal).hsv, s: clamp((event.clientX - r.left) / r.width, 0, 1), v: 1 - clamp((event.clientY - r.top) / r.height, 0, 1) });
  }

  function padKey(area, event) {
    const step = event.shiftKey ? 0.1 : 0.02;
    const delta = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] }[event.key];
    if (!delta) return;
    event.preventDefault();
    const modal = area.closest('[data-kotbo-color-modal]');
    const { hsv } = colorState.get(modal);
    colorFromHsv(modal, { ...hsv, s: clamp(hsv.s + delta[0], 0, 1), v: clamp(hsv.v + delta[1], 0, 1) });
  }

  /* ── Fourchette de montants ───────────────────────────── */

  const MULTIPLIERS = [1, 1.5, 2, 2.5, 3, 4, 5, 6, 7.5];

  function amountSteps({ min, max }) {
    if (max - min < 50) return Array.from({ length: max - min + 1 }, (_, i) => min + i);
    const steps = new Set([min]);
    for (let decade = 1; decade <= max; decade *= 10) {
      for (const multiplier of MULTIPLIERS) {
        const value = Math.round(decade * multiplier);
        if (value > min && value < max) steps.add(value);
      }
    }
    steps.add(max);
    return [...steps].sort((a, b) => a - b);
  }

  function nearestStepIndex(steps, value) {
    if (!Number.isFinite(value) || value <= steps[0]) return 0;
    let best = 0;
    let bestDistance = Infinity;
    steps.forEach((step, index) => {
      const distance = Math.abs(Math.log(step) - Math.log(value));
      if (distance < bestDistance) [best, bestDistance] = [index, distance];
    });
    return best;
  }

  function initAmount(root) {
    const config = JSON.parse(root.dataset.kotboAmount);
    const steps = amountSteps(config);
    const last = steps.length - 1;
    const [low, high] = root.querySelectorAll('input[type="range"]');
    const [minInput, maxInput] = root.querySelectorAll('input[type="hidden"]');
    const band = root.querySelector('.kotbo-amount-range__band');
    const format = (v) => (Number.isFinite(v) ? v.toLocaleString(config.locale) : '-');
    const percent = (i) => (last > 0 ? (i / last) * 100 : 0);
    const value = (input) => (input.value === '' ? NaN : Number(input.value));
    const indexes = () => [nearestStepIndex(steps, value(minInput)), nearestStepIndex(steps, value(maxInput))];

    function paint() {
      const [a, b] = indexes();
      low.max = high.max = last;
      low.value = a;
      high.value = b;
      low.setAttribute('aria-valuetext', format(value(minInput)));
      high.setAttribute('aria-valuetext', format(value(maxInput)));
      band.style.left = `${percent(a)}%`;
      band.style.width = `${Math.max(0, percent(b) - percent(a))}%`;
      band.setAttribute('aria-valuemax', Math.max(0, last - (b - a)));
      band.setAttribute('aria-valuenow', a);
      band.setAttribute('aria-valuetext', `${format(value(minInput))} - ${format(value(maxInput))}`);
    }

    let committed = [minInput.value, maxInput.value];
    function set(min, max, type) {
      const next = [String(min), String(max)];
      const moved = [minInput, maxInput].filter((input, i) => input.value !== next[i]);
      [minInput.value, maxInput.value] = next;
      paint();
      if (type !== 'silent') for (const input of moved) emit(input, 'input');
      if (type === 'change') [minInput, maxInput].forEach((input, i) => { if (committed[i] !== next[i]) emit(input, 'change'); });
      if (type !== 'input') committed = next;
    }
    const commit = () => set(minInput.value, maxInput.value, 'change');

    for (const range of [low, high]) {
      // Seuls les champs cachés parlent au formulaire.
      range.addEventListener('input', (event) => {
        event.stopPropagation();
        const v = steps[+range.value];
        let min = range === low ? v : value(minInput);
        let max = range === high ? v : value(maxInput);
        if (min > max) [min, max] = range === low ? [min, min] : [max, max];
        set(min, max, 'input');
      });
      range.addEventListener('change', (event) => {
        event.stopPropagation();
        commit();
      });
    }

    const shifted = (a, b, delta) => {
      const by = clamp(delta, -a, last - b);
      return by === 0 ? null : [steps[a + by], steps[b + by]];
    };

    let drag = null;
    band.addEventListener('pointerdown', (event) => {
      if (low.disabled) return;
      band.setPointerCapture(event.pointerId);
      const [a, b] = indexes();
      drag = { x: event.clientX, a, b, width: root.clientWidth, values: [minInput.value, maxInput.value] };
    });
    band.addEventListener('pointermove', (event) => {
      if (!drag || drag.width === 0) return;
      const next = shifted(drag.a, drag.b, Math.round(((event.clientX - drag.x) / drag.width) * last));
      set(...(next ?? drag.values), 'input');
    });
    for (const type of ['pointerup', 'pointercancel']) {
      band.addEventListener(type, () => {
        if (drag) commit();
        drag = null;
      });
    }
    band.addEventListener('keydown', (event) => {
      if (low.disabled) return;
      const [a, b] = indexes();
      const delta = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageDown: -5, PageUp: 5, Home: -a, End: last - b }[event.key];
      if (delta === undefined) return;
      event.preventDefault();
      const next = shifted(a, b, delta);
      if (next) set(...next, 'change');
    });

    root.kotbo = { reset: ([min, max]) => set(min, max, 'silent') };
    paint();
  }

  /* ── Plage de dates ───────────────────────────────────── */

  const DRP_LABELS = {
    title: 'Choisir une période', presets: 'Raccourcis', today: "Aujourd'hui", yesterday: 'Hier', last_7: '7 derniers jours',
    last_30: '30 derniers jours', this_month: 'Ce mois-ci', last_month: 'Mois dernier', start: 'Début', end: 'Fin',
    pick_range: 'Choisis un début et une fin', day: '{count} jour', days: '{count} jours', prev_month: 'Mois précédent',
    next_month: 'Mois suivant', prev_year: 'Année précédente', next_year: 'Année suivante', prev_years: 'Années précédentes',
    next_years: 'Années suivantes', choose_month: 'Choisir un mois', choose_year: 'Choisir une année', cancel: 'Annuler', apply: 'Appliquer',
  };

  const dayDiff = (a, b) => Math.round((Date.UTC(b.getFullYear(), b.getMonth(), b.getDate()) - Date.UTC(a.getFullYear(), a.getMonth(), a.getDate())) / 864e5);
  const orderRange = (a, b) => (dayDiff(a, b) < 0 ? [startOfDay(b), startOfDay(a)] : [startOfDay(a), startOfDay(b)]);

  function cellState(day, from, to, hover) {
    if (!from) return null;
    const end = to ?? hover;
    if (!end) return isSameDay(day, from) ? 'single' : null;
    const [a, b] = orderRange(from, end);
    if (isSameDay(a, b)) return isSameDay(day, a) ? 'single' : null;
    if (isSameDay(day, a)) return 'start';
    if (isSameDay(day, b)) return 'end';
    return dayDiff(a, day) > 0 && dayDiff(day, b) > 0 ? 'mid' : null;
  }

  function initDrp(root) {
    const config = JSON.parse(root.dataset.kotboDrp);
    const t = { ...DRP_LABELS, ...config.labels };
    const weekStart = config.weekStartsOn;
    const min = parseDate(config.min);
    const max = parseDate(config.max);
    const [fromInput, toInput] = root.querySelectorAll('input[type="hidden"]');
    const panel = root.querySelector('[data-kotbo-drp-panel]');
    const popover = panel.hasAttribute('popover');
    const trigger = root.querySelector('[popovertarget]');
    const today = startOfDay(new Date());
    const fmt = (d, o) => d.toLocaleDateString(config.locale, o);
    const short = (d, fallback) => (d ? fmt(d, { day: 'numeric', month: 'short', year: 'numeric' }) : fallback);
    const clampDay = (d) => (min && d < min ? min : max && d > max ? max : startOfDay(d));
    const off = (d) => (min && dayDiff(min, d) < 0) || (max && dayDiff(d, max) < 0);
    let from, to, hover, focus, year, month, level, els;

    function reset() {
      from = parseDate(fromInput.value);
      to = parseDate(toInput.value);
      hover = null;
      focus = clampDay(to ?? from ?? today);
      year = focus.getFullYear();
      month = focus.getMonth();
      level = 'days';
    }

    function label() {
      const span = root.querySelector('[data-kotbo-drp-text]');
      if (span) span.textContent = from && to ? `${short(from)} → ${short(to)}` : config.placeholder || t.title;
    }

    function years() {
      const first = year - (((year % 12) + 12) % 12);
      return Array.from({ length: 12 }, (_, i) => first + i);
    }

    function close() {
      if (popover) {
        panel.hidePopover();
        trigger.focus();
      } else {
        reset();
        build();
      }
    }

    function commit(a, b, silent) {
      const changed = fromInput.value !== a || toInput.value !== b;
      fromInput.value = a;
      toInput.value = b;
      reset();
      label();
      if (changed && !silent) {
        emit(fromInput, 'input');
        emit(fromInput, 'change');
      }
    }

    function move(step) {
      if (level !== 'days') year += step * (level === 'months' ? 1 : 12);
      else {
        const next = new Date(year, month + step, 1);
        year = next.getFullYear();
        month = next.getMonth();
      }
      body(step);
    }

    function pick(day) {
      if (off(day)) return;
      focus = day;
      if (!from || to) [from, to] = [day, null];
      else [from, to] = orderRange(from, day);
      hover = null;
      paint();
    }

    function usePreset(a, b) {
      [from, to] = orderRange(clampDay(a), clampDay(b));
      focus = clampDay(b);
      year = focus.getFullYear();
      month = focus.getMonth();
      level = 'days';
      hover = null;
      body(0);
    }

    function setLevel(next) {
      level = next;
      body(0);
      (els.body.querySelector('[aria-pressed="true"]') ?? els.body.querySelector('button'))?.focus();
    }

    function onDayKey(event, day) {
      const col = (day.getDay() - weekStart + 7) % 7;
      const steps = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7, Home: -col, End: 6 - col };
      let target;
      if (event.key in steps) target = addDays(day, steps[event.key]);
      else if (event.key === 'PageUp' || event.key === 'PageDown') {
        const by = event.key === 'PageUp' ? -1 : 1;
        target = new Date(day.getFullYear() + (event.shiftKey ? by : 0), day.getMonth() + (event.shiftKey ? 0 : by), day.getDate());
        // Un 31 qui tombe dans un mois plus court déborde : on revient au dernier jour du mois visé.
        if (target.getDate() !== day.getDate()) target = new Date(target.getFullYear(), target.getMonth(), 0);
      } else return;
      event.preventDefault();
      focus = clampDay(target);
      if (from && !to) hover = focus;
      if (focus.getFullYear() !== year || focus.getMonth() !== month) {
        const dir = focus > new Date(year, month, 1) ? 1 : -1;
        year = focus.getFullYear();
        month = focus.getMonth();
        body(dir);
      } else paint();
      els.body.querySelector(`[data-day="${isoDay(focus)}"]`)?.focus();
    }

    function grid() {
      if (level !== 'days') {
        const items = level === 'months'
          ? Array.from({ length: 12 }, (_, i) => {
              const first = new Date(year, i, 1);
              return h('button', { class: `kotbo-drp-big${year === today.getFullYear() && i === today.getMonth() ? ' kotbo-now' : ''}`, 'aria-pressed': String(year === focus.getFullYear() && i === focus.getMonth()), 'aria-label': fmt(first, { month: 'long', year: 'numeric' }), onclick: () => { month = i; setLevel('days'); } }, capitalize(fmt(first, { month: 'short' })));
            })
          : years().map((y) => h('button', { class: `kotbo-drp-big${y === today.getFullYear() ? ' kotbo-now' : ''}`, 'aria-pressed': String(y === focus.getFullYear()), onclick: () => { year = y; setLevel('months'); } }, String(y)));
        return h('div', { class: 'drp-grid kotbo-drp-track' }, items);
      }
      const lead = (new Date(year, month, 1).getDay() - weekStart + 7) % 7;
      const count = new Date(year, month + 1, 0).getDate();
      const cells = [...Array(lead).fill(null), ...Array.from({ length: count }, (_, i) => new Date(year, month, i + 1))];
      while (cells.length % 7) cells.push(null);
      // 4 janvier 2026 : un dimanche.
      const weekdays = Array.from({ length: 7 }, (_, i) => new Date(2026, 0, 4 + ((i + weekStart) % 7)));
      const rows = [];
      for (let r = 0; r < cells.length; r += 7) {
        rows.push(h('div', { class: 'kotbo-drp-row', role: 'row' }, cells.slice(r, r + 7).map((day, c) => {
          if (!day) return h('div', { role: 'gridcell', 'aria-hidden': 'true' });
          const button = h('button', {
            class: `kotbo-drp-day${isSameDay(day, today) ? ' kotbo-now' : ''}`, 'data-day': isoDay(day), 'aria-disabled': off(day) ? 'true' : null,
            'aria-current': isSameDay(day, today) ? 'date' : null, 'aria-label': fmt(day, { day: 'numeric', month: 'long', year: 'numeric' }),
            onclick: () => pick(day),
            onmouseenter: () => { hover = off(day) ? null : day; paint(); },
            onfocus: () => { focus = day; paint(); },
            onkeydown: (event) => onDayKey(event, day),
          }, String(day.getDate()));
          return h('div', { role: 'gridcell', class: `kotbo-drp-cell${c === 0 ? ' kotbo-first' : ''}${c === 6 ? ' kotbo-last' : ''}` }, button);
        })));
      }
      return h('div', { class: 'drp-grid', role: 'grid', 'aria-label': els.title.textContent },
        h('div', { class: 'kotbo-drp-row kotbo-drp-weekdays', role: 'row' }, weekdays.map((d) => h('span', { role: 'columnheader', 'aria-label': fmt(d, { weekday: 'long' }) }, fmt(d, { weekday: 'narrow' })))),
        rows);
    }

    function body(direction) {
      const range = years();
      const title = level === 'days' ? capitalize(fmt(new Date(year, month, 1), { month: 'long', year: 'numeric' })) : level === 'months' ? String(year) : `${range[0]} – ${range[11]}`;
      els.title.textContent = title;
      els.titleButton.disabled = level === 'years';
      if (level === 'years') els.titleButton.removeAttribute('aria-label');
      else els.titleButton.setAttribute('aria-label', `${title}. ${level === 'days' ? t.choose_month : t.choose_year}`);
      els.prev.setAttribute('aria-label', level === 'days' ? t.prev_month : level === 'months' ? t.prev_year : t.prev_years);
      els.next.setAttribute('aria-label', level === 'days' ? t.next_month : level === 'months' ? t.next_year : t.next_years);
      const wrap = h('div', {}, grid());
      els.body.replaceChildren(wrap);
      if (direction && !reduced()) wrap.animate([{ transform: `translateX(${direction * 32}px)`, opacity: 0 }, { transform: 'none', opacity: 1 }], 180);
      paint();
    }

    function paint() {
      for (const button of els.body.querySelectorAll('[data-day]')) {
        const day = parseDate(button.dataset.day);
        const state = cellState(day, from, to, from && !to ? hover : null);
        const edge = state === 'start' || state === 'end' || state === 'single';
        const cell = button.parentElement;
        cell.classList.remove('kotbo-start', 'kotbo-end', 'single', 'kotbo-mid');
        if (state) cell.classList.add(state);
        cell.setAttribute('aria-selected', state !== null);
        button.classList.toggle('kotbo-edge', edge);
        button.setAttribute('aria-pressed', edge);
        button.tabIndex = isSameDay(day, focus) ? 0 : -1;
      }
      els.range.replaceChildren(short(from, t.start), ' ', h('span', { 'aria-hidden': 'true' }, '→'), h('span', { class: 'kotbo-drp-sr' }, ' – '), ' ', short(to, t.end));
      const count = from && to ? Math.abs(dayDiff(from, to)) + 1 : 0;
      els.count.textContent = count ? (count > 1 ? t.days : t.day).replace('{count}', count) : t.pick_range;
      els.apply.disabled = !count;
    }

    function build() {
      const month1 = new Date(today.getFullYear(), today.getMonth(), 1);
      const presets = [
        [t.today, today, today],
        [t.yesterday, addDays(today, -1), addDays(today, -1)],
        [t.last_7, addDays(today, -6), today],
        [t.last_30, addDays(today, -29), today],
        [t.this_month, month1, today],
        [t.last_month, new Date(today.getFullYear(), today.getMonth() - 1, 1), addDays(month1, -1)],
      ];
      els = {
        title: h('span', { 'aria-live': 'polite' }),
        prev: h('button', { class: 'kotbo-drp-nav', onclick: () => move(-1) }, iconFrom(root, 'prev')),
        next: h('button', { class: 'kotbo-drp-nav', onclick: () => move(1) }, iconFrom(root, 'next')),
        body: h('div', { class: 'kotbo-drp-body', role: 'presentation', onmouseleave: () => { hover = null; paint(); } }),
        range: h('span', { class: 'kotbo-drp-range' }),
        count: h('span', { class: 'kotbo-drp-count' }),
        apply: h('button', { class: 'kotbo-btn kotbo-btn-primary kotbo-btn-sm', onclick: () => {
          if (!from || !to) return;
          commit(isoDay(from), isoDay(to));
          if (popover) close();
          else build();
        } }, t.apply),
      };
      els.titleButton = h('button', { class: 'kotbo-drp-title', onclick: () => setLevel(level === 'days' ? 'months' : 'years') }, els.title);
      panel.replaceChildren(h('div', { class: 'kotbo-drp', role: 'group', 'aria-label': t.title },
        h('div', { class: 'kotbo-drp-presets', role: 'group', 'aria-label': t.presets }, presets.map(([name, a, b]) => h('button', { class: 'kotbo-drp-preset', onclick: () => usePreset(a, b) }, name))),
        h('div', { class: 'kotbo-drp-main' },
          h('div', { class: 'kotbo-drp-head' }, els.titleButton, els.prev, els.next),
          els.body,
          h('div', { class: 'kotbo-drp-foot' },
            h('div', { class: 'kotbo-drp-summary', 'aria-live': 'polite' }, els.range, els.count),
            h('div', { class: 'kotbo-drp-actions' }, h('button', { class: 'kotbo-btn kotbo-btn-ghost kotbo-btn-sm', onclick: close }, t.cancel), els.apply)))));
      body(0);
    }

    function place() {
      // Sous 560 px, le style Svelte compte sur la marge de la feuille qui le contient.
      panel.style.padding = window.innerWidth <= 560 ? '0 0.625rem' : '0';
      const rect = trigger.getBoundingClientRect();
      const width = panel.offsetWidth;
      const height = panel.offsetHeight;
      let top = rect.bottom + 8;
      if (top + height > window.innerHeight - 8) top = Math.max(8, rect.top - 8 - height);
      Object.assign(panel.style, { position: 'fixed', right: 'auto', bottom: 'auto', top: `${top}px`, left: `${clamp(rect.left, 8, Math.max(8, window.innerWidth - width - 8))}px` });
    }

    reset();
    label();
    if (popover) {
      panel.setAttribute('aria-label', t.title);
      panel.addEventListener('beforetoggle', (event) => {
        if (event.newState !== 'open') return;
        reset();
        build();
      });
      panel.addEventListener('toggle', (event) => {
        if (event.newState !== 'open') return;
        place();
        panel.querySelector('[data-day][tabindex="0"]')?.focus();
      });
    } else build();
    root.kotbo = {
      reset: ([a, b]) => {
        commit(a, b, true);
        if (!popover) build();
      },
      place,
    };
  }

  /* ── Calendrier ───────────────────────────────────────── */

  const HOUR = 48;
  const SLOT = 30;
  const SNAP = 15;
  const PHONE_VIEWS = ['day', 'twodays', 'agenda'];
  const VIEW_KEYS = { d: 'day', w: 'week', m: 'month', a: 'agenda' };
  const EVENT_COLORS = {
    meeting: 'var(--color-primary)', call: 'var(--color-success)', absence: 'var(--color-warning)', task: 'var(--color-tertiary)',
    server_event: '#0891b2', giveaway: '#db2777', schedule: '#64748b', testing_end: '#ea580c', sanction_end: '#be123c',
    voice: '#0d9488', coverage: 'var(--color-error)', reminder: '#7c3aed',
  };

  const monday = (d) => addDays(d, -((d.getDay() + 6) % 7));
  const isWeekend = (d) => d.getDay() === 0 || d.getDay() === 6;
  const slotDate = (day, minutes) => {
    const d = startOfDay(day);
    d.setMinutes(minutes);
    return d;
  };

  function layoutDay(items) {
    const sorted = [...items].sort((a, b) => a.start - b.start || b.end - a.end);
    let cluster = [];
    let columns = [];
    let clusterEnd = -Infinity;
    const flush = () => {
      for (const e of cluster) e.cols = columns.length;
      cluster = [];
      columns = [];
    };
    for (const e of sorted) {
      if (e.start >= clusterEnd) {
        flush();
        clusterEnd = -Infinity;
      }
      let col = columns.findIndex((end) => end <= e.start);
      if (col === -1) col = columns.push(e.end) - 1;
      else columns[col] = e.end;
      e.col = col;
      cluster.push(e);
      clusterEnd = Math.max(clusterEnd, e.end);
    }
    flush();
  }

  function initCalendar(root) {
    const config = JSON.parse(root.dataset.kotboCalendar);
    const container = root.querySelector('.kotbo-cal-body');
    const heading = root.querySelector('.kotbo-cal-nav__title');
    const dateInput = root.querySelector('[data-kotbo-date]');
    const locale = config.locale;
    const fmt = (d, o) => d.toLocaleDateString(locale, o);
    const formatTime = (d) => d.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });
    const longDay = { weekday: 'long', day: 'numeric', month: 'long' };
    let view = config.view;
    let current = parseDate(dateInput.value || config.date) ?? new Date();
    let events = [];
    let selected = null;
    let days = [];
    let scroller = null;
    let lastRange = '';
    let suppressClick = false;

    const keyOf = (e) => `${e.type}:${e.id}`;
    const colorOf = (e) => e.data.color ?? EVENT_COLORS[e.type] ?? 'var(--color-outline)';
    const endOf = (e) => e.end ?? new Date(e.start.getTime() + 3600000);
    const isPast = (e) => endOf(e) < new Date();
    const load = (list) => {
      events = list.map((data) => ({ data, id: data.id, type: data.type, title: data.title, start: parseDate(data.start), end: parseDate(data.end), allDay: !!data.all_day })).filter((e) => e.start);
    };
    const eventsOn = (day) => {
      const from = startOfDay(day).getTime();
      const to = addDays(day, 1).getTime();
      return events.filter((e) => e.start.getTime() < to && Math.max(endOf(e).getTime(), e.start.getTime() + 1) > from);
    };
    const sortDay = (list) => list.sort((a, b) => Number(!a.allDay) - Number(!b.allDay) || a.start - b.start);
    const colored = (node, e) => {
      node.style.setProperty('--evt', colorOf(e));
      return node;
    };

    function openEvent(e, target) {
      if (suppressClick) {
        suppressClick = false;
        return;
      }
      selected = keyOf(e);
      for (const node of container.querySelectorAll('[data-key]')) {
        const kind = node.classList.contains('kotbo-cal-chip') ? 'kotbo-cal-chip' : 'kotbo-cal-event';
        node.classList.toggle(`${kind}--selected`, node.dataset.key === selected);
      }
      custom(root, 'kotbo:event', { event: e.data, anchor: target.getBoundingClientRect() });
    }

    const slot = (start, end, anchor) => custom(root, 'kotbo:slot', { start, end, anchor });
    const selectDay = (day, target) => slot(slotDate(day, 540), slotDate(day, 600), target.getBoundingClientRect());
    const onActivate = (action) => (event) => {
      if (event.target !== event.currentTarget || (event.key !== 'Enter' && event.key !== ' ')) return;
      event.preventDefault();
      action(event.currentTarget);
    };

    function chip(e, compact) {
      return colored(h('button', {
        class: `kotbo-cal-chip${selected === keyOf(e) ? ' kotbo-cal-chip--selected' : ''}${isPast(e) ? ' kotbo-cal-chip--past' : ''}`, 'data-key': keyOf(e),
        onclick: (ev) => { ev.stopPropagation(); openEvent(e, ev.currentTarget); },
        onpointerdown: (ev) => ev.stopPropagation(),
      }, !compact && !e.allDay && h('span', { class: 'kotbo-cal-chip__time' }, formatTime(e.start)), h('span', { class: 'kotbo-cal-chip__title' }, e.title)), e);
    }

    function more(count, day) {
      return h('button', { class: 'kotbo-cal-more', onclick: (ev) => { ev.stopPropagation(); api.setView('day', day); } }, config.more.replace('{n}', count));
    }

    function agenda() {
      const list = days.map((date) => ({ date, items: sortDay(eventsOn(date)) })).filter((d) => d.items.length);
      if (!list.length) {
        return h('div', { class: 'kotbo-cal-agenda' }, h('div', { class: 'kotbo-cal-agenda__empty' },
          h('span', { class: 'kotbo-cal-agenda__empty-icon' }, iconFrom(root, 'empty')),
          h('p', { class: 'kotbo-cal-agenda__empty-text' }, config.empty),
          h('button', { class: 'kotbo-btn kotbo-btn-tonal kotbo-btn-sm', onclick: (ev) => {
            const start = new Date(Date.now() + 3600000);
            slot(start, new Date(start.getTime() + 3600000), ev.currentTarget.getBoundingClientRect());
          } }, config.add)));
      }
      return h('div', { class: 'kotbo-cal-agenda' }, list.map(({ date, items }) => {
        const today = isSameDay(date, new Date());
        return h('section', {},
          h('h3', { class: `kotbo-cal-agenda__day${today ? ' kotbo-cal-agenda__day--today' : ''}` }, capitalize(fmt(date, longDay)), today && h('span', { class: 'kotbo-cal-agenda__today-tag' }, ` · ${config.today}`)),
          h('ul', { class: 'kotbo-cal-agenda__list' }, items.map((e) => h('li', {}, colored(h('button', {
            class: `kotbo-cal-agenda__row${isPast(e) ? ' kotbo-cal-agenda__row--past' : ''}`, onclick: (ev) => openEvent(e, ev.currentTarget),
          },
            h('span', { class: 'kotbo-cal-agenda__time' }, e.allDay ? config.allDay : `${formatTime(e.start)} – ${formatTime(endOf(e))}`),
            h('span', { class: 'kotbo-cal-bar' }),
            h('span', { class: 'kotbo-cal-agenda__info' }, h('span', { class: 'kotbo-cal-agenda__title' }, e.title), e.data.staff_name && h('span', { class: 'kotbo-cal-agenda__staff' }, e.data.staff_name)),
            h('span', { class: 'kotbo-cal-agenda__icon' }, iconFrom(root, e.type ?? 'default'))), e)))));
      }));
    }

    function monthView() {
      return [
        h('div', { class: 'kotbo-cal-month-head' }, days.slice(0, 7).map((d) => h('div', { class: 'kotbo-cal-month-head__cell' }, capitalize(fmt(d, { weekday: 'long' }))))),
        h('div', { class: 'kotbo-cal-month-grid' }, days.map((day, i) => {
          const items = sortDay(eventsOn(day));
          return h('div', {
            class: `kotbo-cal-month-cell${day.getMonth() !== current.getMonth() ? ' kotbo-cal-month-cell--out' : ''}${isWeekend(day) ? ' kotbo-cal-off' : ''}`,
            role: 'button', tabindex: '0', 'aria-label': fmt(day, longDay),
            onclick: (ev) => selectDay(day, ev.currentTarget), onkeydown: onActivate((target) => selectDay(day, target)),
          },
            h('button', { class: `kotbo-cal-month-day${isSameDay(day, new Date()) ? ' kotbo-cal-month-day--today' : ''}`, onclick: (ev) => { ev.stopPropagation(); api.setView('day', day); } },
              day.getDate() === 1 || i === 0 ? fmt(day, { day: 'numeric', month: 'short' }) : String(day.getDate())),
            h('div', { class: 'kotbo-cal-month-events' }, items.slice(0, 3).map((e) => chip(e, false)), items.length > 3 && more(items.length - 3, day)));
        })),
      ];
    }

    function startDrag(item, dayIndex, node, down, mode) {
      down.stopPropagation();
      const e = item.event;
      if (down.pointerType !== 'mouse' || down.button !== 0) return;
      if (!(mode === 'move' ? e.data.movable : e.data.resizable)) return;
      down.preventDefault();
      const duration = item.end - item.start;
      let drag = null;
      let ghost = null;
      const move = (ev) => {
        if (!drag && Math.hypot(ev.clientX - down.clientX, ev.clientY - down.clientY) < 4) return;
        const delta = Math.round((((ev.clientY - down.clientY) / HOUR) * 60) / SNAP) * SNAP;
        if (mode === 'resize') {
          drag = { day: dayIndex, start: item.start, end: clamp(item.end + delta, item.start + SNAP, 1440) };
        } else {
          const column = document.elementFromPoint(ev.clientX, ev.clientY)?.closest('[data-day-index]');
          const day = column && container.contains(column) ? Number(column.dataset.dayIndex) : (drag?.day ?? dayIndex);
          const start = clamp(item.start + delta, 0, 1440 - duration);
          drag = { day, start, end: start + duration };
        }
        node.classList.add('kotbo-cal-event--dragging');
        ghost?.remove();
        ghost = colored(h('div', { class: 'kotbo-cal-event kotbo-cal-event--ghost', 'aria-hidden': 'true' },
          h('span', { class: 'kotbo-cal-event__title' }, e.title),
          h('span', { class: 'kotbo-cal-event__meta' }, `${formatTime(slotDate(days[drag.day], drag.start))} – ${formatTime(slotDate(days[drag.day], drag.end))}`)), e);
        Object.assign(ghost.style, { top: `${(drag.start / 60) * HOUR}px`, height: `${((drag.end - drag.start) / 60) * HOUR - 2}px`, left: '1px', width: 'calc(100% - 4px)' });
        container.querySelector(`[data-day-index="${drag.day}"]`).append(ghost);
      };
      const up = () => {
        window.removeEventListener('pointermove', move);
        window.removeEventListener('pointerup', up);
        ghost?.remove();
        node.classList.remove('kotbo-cal-event--dragging');
        if (!drag) return;
        suppressClick = true;
        setTimeout(() => { suppressClick = false; });
        const start = slotDate(days[drag.day], drag.start);
        const end = slotDate(days[drag.day], drag.end);
        if (custom(root, 'kotbo:move', { event: e.data, start, end })) {
          e.start = start;
          e.end = end;
          e.data.start = start.toISOString();
          e.data.end = end.toISOString();
          render();
        }
      };
      window.addEventListener('pointermove', move);
      window.addEventListener('pointerup', up);
    }

    function columnDown(dayIndex, down) {
      if (down.button !== 0) return;
      const column = down.currentTarget;
      const minutesAt = (y) => clamp(Math.floor((((y - column.getBoundingClientRect().top) / HOUR) * 60) / SLOT) * SLOT, 0, 1440 - SLOT);
      const first = minutesAt(down.clientY);
      let last = first;
      const finish = () => {
        const from = Math.min(first, last);
        const to = Math.max(first, last) + SLOT;
        const rect = column.getBoundingClientRect();
        slot(slotDate(days[dayIndex], from), slotDate(days[dayIndex], to), new DOMRect(rect.left, rect.top + (from / 60) * HOUR, rect.width, ((to - from) / 60) * HOUR));
      };
      if (down.pointerType !== 'mouse') {
        const done = (up) => {
          window.removeEventListener('pointerup', done);
          window.removeEventListener('pointercancel', done);
          if (up.type === 'pointerup' && Math.hypot(up.clientX - down.clientX, up.clientY - down.clientY) <= 10) finish();
        };
        window.addEventListener('pointerup', done);
        window.addEventListener('pointercancel', done);
        return;
      }
      down.preventDefault();
      const box = h('div', { class: 'kotbo-cal-selection' });
      const paint = () => {
        const from = Math.min(first, last);
        const to = Math.max(first, last) + SLOT;
        box.style.top = `${(from / 60) * HOUR}px`;
        box.style.height = `${((to - from) / 60) * HOUR}px`;
        box.textContent = `${formatTime(slotDate(days[dayIndex], from))} – ${formatTime(slotDate(days[dayIndex], to))}`;
      };
      paint();
      column.append(box);
      const move = (ev) => {
        last = minutesAt(ev.clientY);
        paint();
      };
      const up = () => {
        window.removeEventListener('pointermove', move);
        window.removeEventListener('pointerup', up);
        box.remove();
        finish();
      };
      window.addEventListener('pointermove', move);
      window.addEventListener('pointerup', up);
    }

    function timeColumn(day, i) {
      const from = startOfDay(day).getTime();
      const items = eventsOn(day).filter((e) => !e.allDay).map((event) => {
        const start = Math.max(0, (event.start.getTime() - from) / 60000);
        return { event, start, end: Math.max(Math.min(1440, (endOf(event).getTime() - from) / 60000), start + 20) };
      });
      layoutDay(items);
      const column = h('div', {
        class: 'kotbo-cal-col', 'data-day-index': i, role: 'button', tabindex: '0', 'aria-label': fmt(day, longDay),
        onpointerdown: (ev) => columnDown(i, ev), onkeydown: onActivate((target) => selectDay(day, target)),
      }, Array.from({ length: 24 }, (_, hour) => h('div', { class: `kotbo-cal-hour-cell${isWeekend(day) || hour < 8 || hour >= 18 ? ' kotbo-cal-off' : ''}` })));
      for (const item of items) {
        const e = item.event;
        const height = ((item.end - item.start) / 60) * HOUR;
        const node = colored(h('button', {
          class: `kotbo-cal-event${selected === keyOf(e) ? ' kotbo-cal-event--selected' : ''}${isPast(e) ? ' kotbo-cal-event--past' : ''}${e.data.movable ? ' kotbo-cal-event--movable' : ''}`, 'data-key': keyOf(e),
          onclick: (ev) => { ev.stopPropagation(); openEvent(e, ev.currentTarget); },
          onpointerdown: (ev) => startDrag(item, i, ev.currentTarget, ev, 'move'),
        },
          h('span', { class: 'kotbo-cal-event__title' }, e.title),
          height >= 36 && h('span', { class: 'kotbo-cal-event__meta' }, `${formatTime(e.start)} – ${formatTime(endOf(e))}`),
          height >= 56 && e.data.staff_name && h('span', { class: 'kotbo-cal-event__meta' }, e.data.staff_name)), e);
        Object.assign(node.style, { top: `${(item.start / 60) * HOUR}px`, height: `${height - 2}px`, left: `calc(${(item.col / item.cols) * 100}% + 1px)`, width: `calc(${100 / item.cols}% - 4px)` });
        if (e.data.resizable) node.append(h('span', { class: 'kotbo-cal-event__resize', 'aria-hidden': 'true', onpointerdown: (ev) => startDrag(item, i, node, ev, 'resize') }));
        column.append(node);
      }
      if (isSameDay(day, new Date())) column.append(h('div', { class: 'kotbo-cal-now', 'aria-hidden': 'true' }));
      return column;
    }

    function timeView() {
      const row = (className, ...children) => {
        const node = h('div', { class: className }, ...children);
        node.style.setProperty('--cols', days.length);
        return node;
      };
      scroller = h('div', { class: 'kotbo-cal-time-scroll' });
      const grid = row('kotbo-cal-row kotbo-cal-row--relative',
        h('div', { class: 'kotbo-cal-hours-gutter' }, Array.from({ length: 23 }, (_, i) => {
          const label = h('span', { class: 'kotbo-cal-hour' }, `${pad(i + 1)}:00`);
          label.style.top = `${(i + 1) * HOUR}px`;
          return label;
        })),
        days.map(timeColumn));
      grid.style.height = `${24 * HOUR}px`;
      scroller.append(grid);
      return [
        row('kotbo-cal-row kotbo-cal-row--head', h('div'), days.map((day) => h('button', { class: `kotbo-cal-day-head${isSameDay(day, new Date()) ? ' kotbo-cal-day-head--today' : ''}`, onclick: () => api.setView('day', day) },
          h('span', { class: 'kotbo-cal-day-head__num' }, String(day.getDate())),
          h('span', { class: 'kotbo-cal-day-head__name' }, fmt(day, { weekday: view === 'day' ? 'long' : 'short' }))))),
        row('kotbo-cal-row kotbo-cal-row--head', h('div', { class: 'kotbo-cal-gutter-label' }, config.allDay), days.map((day) => {
          const items = eventsOn(day).filter((e) => e.allDay);
          return h('div', { class: 'kotbo-cal-allday', role: 'button', tabindex: '-1', onclick: (ev) => selectDay(day, ev.currentTarget) },
            items.slice(0, 3).map((e) => chip(e, true)), items.length > 3 && more(items.length - 3, day));
        })),
        scroller,
      ];
    }

    function tick() {
      const now = new Date();
      const line = container.querySelector('.kotbo-cal-now');
      if (line) line.style.top = `${((now.getHours() * 60 + now.getMinutes()) / 60) * HOUR}px`;
    }

    function render(keepScroll = true) {
      const top = keepScroll ? scroller?.scrollTop : undefined;
      let range;
      const first = new Date(current.getFullYear(), current.getMonth(), 1);
      if (view === 'day') range = [startOfDay(current)];
      else if (view === 'twodays') range = [startOfDay(current), addDays(current, 1)];
      else if (view === 'week') range = Array.from({ length: 7 }, (_, i) => addDays(monday(current), i));
      else if (view === 'agenda') range = Array.from({ length: new Date(current.getFullYear(), current.getMonth() + 1, 0).getDate() }, (_, i) => addDays(first, i));
      else range = Array.from({ length: 42 }, (_, i) => addDays(monday(first), i));
      days = view === 'week' && config.showWeekend === 'auto' ? range.filter((d) => !isWeekend(d) || eventsOn(d).length) : range;

      let title;
      const a = days[0];
      const b = days.at(-1);
      if (view === 'day') title = capitalize(fmt(current, { ...longDay, year: 'numeric' }));
      else if (view === 'month' || view === 'agenda') title = capitalize(fmt(current, { month: 'long', year: 'numeric' }));
      else if (a.getMonth() === b.getMonth()) title = `${a.getDate()} – ${b.getDate()} ${fmt(b, { month: 'long', year: 'numeric' })}`;
      else title = `${fmt(a, { day: 'numeric', month: 'short' })} – ${fmt(b, { day: 'numeric', month: 'short', year: 'numeric' })}`;
      heading.textContent = title;
      root.setAttribute('aria-label', title);

      scroller = null;
      const content = view === 'agenda' ? agenda() : view === 'month' ? monthView() : timeView();
      container.replaceChildren(...[content].flat());
      if (scroller) {
        const now = new Date();
        const hour = days.some((d) => isSameDay(d, now)) ? clamp(now.getHours() - 2, 0, 17) : 8;
        scroller.scrollTop = top ?? hour * HOUR;
      }
      tick();

      const end = new Date(range.at(-1));
      end.setHours(23, 59, 59, 999);
      const signature = `${range[0].getTime()}|${end.getTime()}`;
      if (signature !== lastRange) {
        lastRange = signature;
        custom(root, 'kotbo:range', { start: range[0], end });
      }
    }

    function navigate(date) {
      current = date;
      const value = isoDay(current);
      const changed = dateInput.value !== value;
      dateInput.value = value;
      render(false);
      if (changed) emit(dateInput, 'change');
    }

    function shift(direction) {
      const step = { day: 1, twodays: 2, week: 7 }[view];
      navigate(step ? addDays(current, step * direction) : new Date(current.getFullYear(), current.getMonth() + direction, 1));
    }

    const api = {
      setEvents(list) {
        load(list);
        render();
      },
      setDate(date) {
        navigate(typeof date === 'string' ? parseDate(date) ?? current : date);
      },
      setView(next, date) {
        view = next;
        const choice = root.querySelector('[data-kotbo-choice]');
        if (choice) setChoice(choice, view, true);
        navigate(date ?? current);
      },
      shortcut(event) {
        const key = event.key.toLowerCase();
        if (event.key === 'ArrowLeft') shift(-1);
        else if (event.key === 'ArrowRight') shift(1);
        else if (key === 't') navigate(new Date());
        else if (VIEW_KEYS[key]) api.setView(VIEW_KEYS[key]);
        else return;
        event.preventDefault();
      },
      tick,
    };

    root.querySelector('.kotbo-cal-nav__today').addEventListener('click', () => navigate(new Date()));
    for (const arrow of root.querySelectorAll('[data-kotbo-step]')) arrow.addEventListener('click', () => shift(Number(arrow.dataset.kotboStep)));
    root.addEventListener('change', (event) => {
      if (!event.target.closest('[data-kotbo-choice]')) return;
      event.stopPropagation();
      api.setView(event.target.value);
    });
    container.addEventListener('pointerdown', (down) => {
      if (down.pointerType === 'mouse') return;
      const t0 = Date.now();
      const done = (up) => {
        window.removeEventListener('pointerup', done);
        window.removeEventListener('pointercancel', done);
        const dx = up.clientX - down.clientX;
        if (up.type === 'pointerup' && Math.abs(dx) > 60 && Math.abs(dx) > Math.abs(up.clientY - down.clientY) * 1.5 && Date.now() - t0 < 800) shift(dx < 0 ? 1 : -1);
      };
      window.addEventListener('pointerup', done);
      window.addEventListener('pointercancel', done);
    });

    root.kotboCalendar = api;
    root.kotbo = api;
    load(config.events);
    if (window.matchMedia('(max-width: 640px)').matches && !PHONE_VIEWS.includes(view)) {
      view = 'day';
      const choice = root.querySelector('[data-kotbo-choice]');
      if (choice) setChoice(choice, view, true);
    }
    dateInput.value = isoDay(current);
    render(false);
  }

  setInterval(() => {
    for (const root of document.querySelectorAll('[data-kotbo-calendar]')) root.kotboCalendar?.tick();
  }, 60000);

  /* ── Initialisation ───────────────────────────────────── */

  const INITS = [
    ['[data-kotbo-amount]', initAmount],
    ['[data-kotbo-drp]', initDrp],
    ['[data-kotbo-calendar]', initCalendar],
  ];

  /** Initialise les composants de `scope` qui ne le sont pas encore. */
  function init(scope = document) {
    for (const [selector, setup] of INITS) {
      const found = [...scope.querySelectorAll(selector)];
      if (scope.matches?.(selector)) found.push(scope);
      for (const node of found) if (!node.kotbo) setup(node);
    }
  }
  window.kotboForms = init;

  function start() {
    init();
    new MutationObserver((records) => {
      for (const record of records) {
        for (const node of record.addedNodes) if (node.nodeType === 1 && node.isConnected) init(node);
      }
    }).observe(document.documentElement, { childList: true, subtree: true });
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start);
  else setTimeout(start);

  /* ── Délégation ───────────────────────────────────────── */

  // Les champs de recherche et les réglages internes ne portent aucune valeur de formulaire :
  // leurs événements ne doivent pas faire croire que le formulaire a changé.
  const INTERNAL = '.kotbo-sselect__input, .kotbo-mselect__input, [data-kotbo-color-modal] input';
  document.addEventListener('change', (event) => {
    if (event.target.matches(INTERNAL)) event.stopPropagation();
  }, true);

  document.addEventListener('input', (event) => {
    const target = event.target;
    if (target.matches('.kotbo-sselect__input')) {
      event.stopPropagation();
      const s = ss(target.closest('[data-kotbo-sselect]'));
      ssShow(s);
      ssFilter(s);
      ssClearable(s);
    } else if (target.matches('.kotbo-mselect__input')) {
      event.stopPropagation();
      msRefresh(ms(target.closest('[data-kotbo-mselect]')), true);
    } else if (target.matches('.kotbo-color-hue')) {
      event.stopPropagation();
      const modal = target.closest('[data-kotbo-color-modal]');
      colorFromHsv(modal, { ...colorState.get(modal).hsv, h: Number(target.value) });
    } else if (target.matches('.kotbo-color-hex-input')) {
      event.stopPropagation();
      colorFromHex(target.closest('[data-kotbo-color-modal]'), target.value);
    }
  }, true);

  // Sur la phase de capture : passer avant la fermeture des modales de kotbo.js.
  document.addEventListener('keydown', (event) => {
    const target = event.target;
    if (target.matches?.('.kotbo-sselect__input')) return ssKey(ss(target.closest('[data-kotbo-sselect]')), event);
    if (target.matches?.('.kotbo-mselect__input')) return msKey(ms(target.closest('[data-kotbo-mselect]')), event);
    if (target.matches?.('.kotbo-color-pad')) return padKey(target, event);
    if (target.matches?.('.kotbo-color-hex-input') && event.key === 'Enter') {
      event.preventDefault();
      return target.closest('[data-kotbo-color-modal]').querySelector('[data-kotbo-color-apply]').click();
    }
    const popover = target.closest?.('[data-kotbo-drp-panel][popover]');
    if (popover && event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      popover.hidePopover();
      popover.parentElement.querySelector('[popovertarget]').focus();
    }
  }, true);

  document.addEventListener('keydown', (event) => {
    const target = event.target;
    const radio = target.closest?.('[data-kotbo-choice] [role="radiogroup"]');
    if (radio) {
      const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
      if (!step) return;
      event.preventDefault();
      const buttons = [...radio.querySelectorAll('[role="radio"]')];
      const from = Math.max(0, buttons.findIndex((b) => b.getAttribute('aria-checked') === 'true'));
      const next = buttons[(from + step + buttons.length) % buttons.length];
      next.focus();
      return setChoice(radio.parentElement, next.dataset.kotboValue);
    }
    // Raccourcis du calendrier : celui qui a le focus, sinon le premier de la page.
    if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) return;
    if (target.closest?.('input, textarea, select, [contenteditable="true"], [role="slider"], [role="tablist"], [popover]')) return;
    if (document.querySelector('.kotbo-modal:not([hidden])')) return;
    const calendar = target.closest?.('[data-kotbo-calendar]') ?? document.querySelector('[data-kotbo-calendar]');
    if (calendar?.offsetParent) calendar.kotboCalendar?.shortcut(event);
  });

  document.addEventListener('click', (event) => {
    const target = event.target;
    const choice = target.closest('[data-kotbo-choice] [data-kotbo-value]');
    if (choice) return setChoice(choice.closest('[data-kotbo-choice]'), choice.dataset.kotboValue);

    const sselect = target.closest('[data-kotbo-sselect]');
    if (sselect) {
      const s = ss(sselect);
      const option = target.closest('.kotbo-sselect__option');
      if (option) return ssSet(s, option.dataset.kotboValue);
      if (target.closest('.kotbo-sselect__create')) return ssCreate(s);
      if (target.closest('.kotbo-sselect__clear')) return ssSet(s, '');
      if (target === s.input) return ssShow(s);
      return;
    }

    const mselect = target.closest('[data-kotbo-mselect]');
    if (mselect) {
      const m = ms(mselect);
      if (m.input.disabled) return;
      const option = target.closest('.kotbo-mselect__option');
      if (option) return msToggle(m, option.dataset.kotboValue);
      const remove = target.closest('.kotbo-mselect__pill-remove');
      if (remove) {
        const id = remove.parentElement.dataset.kotboValue;
        msSet(m, msValues(m).filter((v) => v !== id));
        return m.input.focus();
      }
      if (target.closest('.kotbo-mselect__box')) {
        m.input.focus();
        msRefresh(m, true);
      }
      return;
    }

    const trigger = target.closest('[data-kotbo-color] .kotbo-color-trigger');
    if (trigger) return colorOpen(trigger.closest('[data-kotbo-color]'));

    const modal = target.closest('[data-kotbo-color-modal]');
    if (!modal) return;
    const swatch = target.closest('.kotbo-color-swatch');
    if (swatch) return colorFromHex(modal, swatch.dataset.kotboValue);
    if (target.closest('[data-kotbo-color-apply]')) {
      const { text, owner } = colorState.get(modal);
      const hex = normalizeHex(text);
      if (hex) colorSet(owner, hex);
    }
    if (target.closest('.kotbo-color-eyedropper')) {
      new window.EyeDropper().open().then(({ sRGBHex }) => colorFromHex(modal, sRGBHex), () => {});
    }
  });

  // La liste ne doit pas prendre le focus au champ de recherche.
  document.addEventListener('mousedown', (event) => {
    if (event.target.closest('.kotbo-sselect__menu, .kotbo-mselect__listbox, .kotbo-sselect__clear')) event.preventDefault();
  });

  document.addEventListener('pointerdown', (event) => {
    const area = event.target.closest('.kotbo-color-pad');
    if (!area) return;
    area.setPointerCapture(event.pointerId);
    padMove(area, event);
  });
  document.addEventListener('pointermove', (event) => {
    const area = event.buttons === 1 && event.target.closest?.('.kotbo-color-pad');
    if (area) padMove(area, event);
  });

  document.addEventListener('focusin', (event) => {
    if (event.target.matches('.kotbo-sselect__input')) ssShow(ss(event.target.closest('[data-kotbo-sselect]')));
    else if (event.target.matches('.kotbo-mselect__input')) msRefresh(ms(event.target.closest('[data-kotbo-mselect]')), true);
  });
  document.addEventListener('focusout', (event) => {
    const root = event.target.closest?.('[data-kotbo-sselect], [data-kotbo-mselect]');
    if (!root || root.contains(event.relatedTarget) || !root.isConnected) return;
    if (root.matches('[data-kotbo-sselect]')) ssClose(ss(root));
    else msRefresh(ms(root), false);
  });

  const reposition = () => {
    for (const menu of document.querySelectorAll('.kotbo-sselect__menu:popover-open')) ssPlace(ss(menu.closest('[data-kotbo-sselect]')));
    for (const panel of document.querySelectorAll('[data-kotbo-drp-panel]:popover-open')) panel.closest('[data-kotbo-drp]').kotbo.place();
  };
  window.addEventListener('scroll', reposition, true);
  window.addEventListener('resize', reposition);

  // Un champ caché ne suit pas `form.reset()` : on remet la valeur rendue par le serveur.
  document.addEventListener('reset', (event) => {
    setTimeout(() => {
      if (event.defaultPrevented) return;
      for (const root of event.target.querySelectorAll('[data-kotbo-default]')) {
        const value = root.dataset.kotboDefault;
        if (root.matches('[data-kotbo-choice]')) setChoice(root, value, true);
        else if (root.matches('[data-kotbo-sselect]')) ssSet(ss(root), value, true);
        else if (root.matches('[data-kotbo-mselect]')) msSet(ms(root), JSON.parse(value).map(String), true);
        else if (root.matches('[data-kotbo-color]')) colorSet(root, value, true);
        else root.kotbo?.reset(JSON.parse(value));
      }
    });
  });
})();

// Retours à l'utilisateur : toasts, confirmation, modifications non enregistrées, actualisation.
;(() => {
  const icons = { success: 'check_circle', error: 'error', warning: 'warning', info: 'info' };
  const MAX_VISIBLE = 4;
  const UNDO_DURATION = 6000;

  function element(tag, className, text) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  /* ── Toasts ─────────────────────────────────────────────── */

  const toasts = new Map();

  function container() {
    let box = document.querySelector('.kotbo-toast-container');
    if (!box) {
      box = element('div', 'kotbo-toast-container');
      box.setAttribute('aria-live', 'polite');
      box.setAttribute('aria-relevant', 'additions');
      document.body.append(box);
    }
    return box;
  }

  function icon(name) {
    const source = document.querySelector('template[data-kotbo-toast-icons]')?.content.querySelector(`[data-icon="${name}"] > *`);
    return source ? source.cloneNode(true) : null;
  }

  function stop(item) {
    if (!item.handle) return;
    clearTimeout(item.handle);
    item.handle = null;
    item.remaining = Math.max(0, item.remaining - (Date.now() - item.startedAt));
  }

  function run(id) {
    const item = toasts.get(id);
    if (!item || item.handle || item.remaining <= 0 || item.hovered || item.focused) return;
    item.startedAt = Date.now();
    item.handle = setTimeout(() => remove(id), item.remaining);
  }

  function schedule(id, duration) {
    const item = toasts.get(id);
    stop(item);
    item.remaining = duration;
    run(id);
  }

  function sync(id) {
    const item = toasts.get(id);
    if (!item) return;
    const paused = item.hovered || item.focused;
    const countdown = item.node.querySelector('.kotbo-toast__countdown');
    if (countdown) countdown.style.animationPlayState = paused ? 'paused' : 'running';
    if (paused) stop(item);
    else run(id);
  }

  let counter = 0;

  function push(message, type, duration, action, pending) {
    const box = container();
    const id = `kotbo-toast-${++counter}`;
    const node = element('div', `kotbo-toast kotbo-toast--${type}`);
    node.id = id;
    if (type === 'error') node.setAttribute('role', 'alert');
    if (pending && duration > 0) {
      const countdown = element('span', 'kotbo-toast__countdown');
      countdown.style.animationDuration = `${duration}ms`;
      countdown.setAttribute('aria-hidden', 'true');
      node.append(countdown);
    }
    const mark = element('span', 'kotbo-toast__icon');
    const svg = icon(type);
    if (svg) mark.append(svg);
    node.append(mark, element('p', 'kotbo-toast__msg', message));
    if (action) {
      const button = element('button', 'kotbo-toast__action', action.label);
      button.type = 'button';
      button.addEventListener('click', async () => {
        try {
          await action.onClick();
        } catch (error) {
          console.error('Toast action failed:', error);
        }
        remove(id);
      });
      node.append(button);
    }
    const close = element('button', 'kotbo-toast__close');
    close.type = 'button';
    close.setAttribute('aria-label', box.dataset.closeLabel || 'Fermer');
    close.append(icon('close') || '×');
    close.addEventListener('click', () => remove(id));
    node.append(close);

    const item = { node, type, message, pending, handle: null, remaining: 0, startedAt: 0, hovered: false, focused: false };
    node.addEventListener('mouseenter', () => { item.hovered = true; sync(id); });
    node.addEventListener('mouseleave', () => { item.hovered = false; sync(id); });
    node.addEventListener('focusin', () => { item.focused = true; sync(id); });
    node.addEventListener('focusout', (event) => { item.focused = node.contains(event.relatedTarget); sync(id); });
    toasts.set(id, item);
    box.append(node);
    while (toasts.size > MAX_VISIBLE) remove(toasts.keys().next().value);
    schedule(id, duration);
    return id;
  }

  async function commit(pending) {
    if (pending.done) return;
    pending.done = true;
    try {
      await pending.commit();
      pending.resolve(true);
    } catch (error) {
      console.error('Undoable action failed:', error);
      pending.onError?.(error);
      if (!pending.quietError) add(document.querySelector('.kotbo-toast-container')?.dataset.failedLabel || "L'action a échoué.", 'error');
      pending.resolve(false);
    }
  }

  function remove(id) {
    const item = toasts.get(id);
    if (!item) return;
    stop(item);
    toasts.delete(id);
    item.node.remove();
    if (item.pending) commit(item.pending);
  }

  function add(message, type = 'info', duration = 5000, action) {
    if (!Object.hasOwn(icons, type)) type = 'info';
    message = String(message);
    for (const [id, item] of toasts) {
      // Un toast retiré du DOM par un échange de page ne compte plus.
      if (!item.node.isConnected) remove(id);
      else if (!item.pending && item.type === type && item.message === message) return schedule(id, duration), id;
    }
    return push(message, type, duration, action);
  }

  window.kotboToast = {
    add,
    remove,
    success: (message, duration, action) => add(message, 'success', duration, action),
    error: (message, duration, action) => add(message, 'error', duration, action),
    info: (message, duration, action) => add(message, 'info', duration, action),
    warning: (message, duration, action) => add(message, 'warning', duration, action),
    /** `commit` n'est appelé qu'à l'expiration ou à la fermeture ; « Annuler » l'empêche. */
    undoable(message, options) {
      return new Promise((resolve) => {
        const pending = { ...options, resolve, done: false };
        push(String(message), 'success', options.duration ?? UNDO_DURATION, {
          label: container().dataset.undoLabel || 'Annuler',
          onClick() {
            if (pending.done) return;
            pending.done = true;
            pending.onUndo?.();
            resolve(false);
          },
        }, pending);
      });
    },
  };

  window.addEventListener('pagehide', () => {
    for (const [id, item] of [...toasts]) if (item.pending) remove(id);
  });

  // En-tête htmx : `HX-Trigger: {"kotboToast": {"type": "success", "message": "…"}}`.
  document.addEventListener('kotboToast', (event) => {
    const { message, type, duration } = event.detail || {};
    if (message) add(message, type, duration);
  });

  function flashes() {
    for (const node of document.querySelectorAll('[data-kotbo-flash]')) {
      const { kotboFlash: type, duration } = node.dataset;
      const message = node.textContent;
      node.remove();
      // Le délai laisse la région `aria-live` s'installer avant qu'on y écrive.
      setTimeout(() => add(message, type, Number(duration ?? 5000)), 100);
    }
  }

  /* ── Confirmation ───────────────────────────────────────── */

  function confirmBusy(form, busy) {
    const button = form.querySelector('[type="submit"]');
    button.querySelector('.kotbo-btn-spinner')?.remove();
    if (busy) {
      const spinner = element('span', 'kotbo-btn-spinner');
      spinner.setAttribute('aria-hidden', 'true');
      button.prepend(spinner);
      button.setAttribute('aria-busy', 'true');
    } else {
      button.removeAttribute('aria-busy');
    }
    const input = form.querySelector('[data-kotbo-require]');
    button.disabled = busy || (!!input && input.value !== input.dataset.kotboRequire);
  }

  function confirmClose(modal) {
    // La pile des modales appartient à kotbo.js : on passe par son bouton de fermeture.
    if (!modal.hidden) modal.querySelector('[data-kotbo-close]').click();
  }

  document.addEventListener('click', (event) => {
    const opener = event.target.closest('[data-kotbo-open]');
    if (!opener) return;
    const modal = document.getElementById(opener.dataset.kotboOpen);
    if (!modal?.hasAttribute('data-kotbo-confirm')) return;
    const form = modal.querySelector('form');
    const input = form.querySelector('[data-kotbo-require]');
    if (input) input.value = '';
    confirmBusy(form, false);
    modal.querySelector('[data-autofocus]')?.focus();
  });

  document.addEventListener('input', (event) => {
    const input = event.target.closest('[data-kotbo-require]');
    if (input) input.form.querySelector('[type="submit"]').disabled = input.value !== input.dataset.kotboRequire;
  });

  document.addEventListener('submit', (event) => {
    const form = event.target;
    const modal = form.closest('[data-kotbo-confirm]');
    if (!modal) return;
    const handled = event.defaultPrevented; // htmx écoute sur le formulaire et passe avant.
    const confirm = new CustomEvent('kotbo:confirm', {
      bubbles: true,
      cancelable: true,
      detail: { form, close: () => confirmClose(modal) },
    });
    const keep = !modal.dispatchEvent(confirm);
    if (keep || handled || form.hasAttribute('action')) {
      if (keep) event.preventDefault();
      confirmBusy(form, true);
    } else {
      event.preventDefault();
      confirmClose(modal);
    }
  });

  /* ── Modifications non enregistrées ─────────────────────── */

  const snapshots = new WeakMap();
  let owner = null; // { id, label, onSave, onReset, form? }
  let saving = false;
  let restoring = false;

  const controls = (form) => [...form.elements].filter((el) => !['button', 'submit', 'reset', 'image', 'fieldset'].includes(el.type) && el.tagName !== 'BUTTON');

  function read(el) {
    if (el.type === 'checkbox' || el.type === 'radio') return el.checked;
    if (el.type === 'select-multiple') return JSON.stringify([...el.options].map((o) => o.selected));
    return el.value;
  }

  const snapshot = (form) => snapshots.set(form, controls(form).map((el) => [el, read(el)]));

  function changed(form) {
    const saved = snapshots.get(form);
    const now = controls(form);
    return now.length !== saved.length || now.some((el, i) => el !== saved[i][0] || read(el) !== saved[i][1]);
  }

  function restore(form) {
    restoring = true;
    for (const [el, value] of snapshots.get(form)) {
      if (read(el) === value) continue;
      if (el.type === 'checkbox' || el.type === 'radio') el.checked = value;
      else if (el.type === 'select-multiple') JSON.parse(value).forEach((on, i) => (el.options[i].selected = on));
      else el.value = value;
      const toggle = el.type === 'hidden' ? el.previousElementSibling : null;
      if (toggle?.matches('[data-kotbo-toggle]')) {
        toggle.setAttribute('aria-checked', value);
        toggle.classList.toggle('kotbo-switch--checked', value === 'true');
      }
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
    }
    restoring = false;
  }

  function render() {
    for (const bar of document.querySelectorAll('[data-kotbo-unsaved]')) {
      const form = bar.dataset.kotboUnsaved;
      const mine = owner && (!form || owner.id === form);
      bar.hidden = !(mine || bar.hasAttribute('data-visible'));
      const subtitle = bar.querySelector('.kotbo-unsaved-bar__subtitle');
      const text = bar.dataset.subtitle || (mine && owner.label) || '';
      if (subtitle.textContent !== text) subtitle.textContent = text;
      subtitle.hidden = !text;
      for (const button of bar.querySelectorAll('button')) button.disabled = saving;
      bar.querySelector('[data-kotbo-idle]').style.display = saving ? 'none' : 'contents';
      bar.querySelector('[data-kotbo-saving]').style.display = saving ? 'contents' : 'none';
    }
  }

  function track(action) {
    document.dispatchEvent(new CustomEvent('kotbo:unsaved', { detail: { action } }));
  }

  function clear() {
    owner = null;
    saving = false;
    render();
  }

  function saved() {
    if (owner?.form) snapshot(owner.form);
    track('save');
    clear();
  }

  function failed() {
    saving = false;
    track('save_failed');
    render();
  }

  window.kotboUnsaved = {
    register({ id, label = '', onSave, onReset }) {
      owner = { id: id ?? label, label, onSave, onReset };
      render();
    },
    release(id) {
      if (owner?.id === id) clear();
    },
    clear,
    saved,
    failed,
    async save() {
      if (!owner || saving) return false;
      // Un formulaire passe à « Enregistrement » à son événement `submit`, donc après validation.
      if (owner.form) return owner.form.requestSubmit(), true;
      if (!owner.onSave) return false;
      const current = owner;
      saving = true;
      render();
      try {
        if ((await current.onSave()) === false) return failed(), false;
        if (owner === current) saved();
        return true;
      } catch (error) {
        console.error('Save failed:', error);
        failed();
        return false;
      }
    },
    reset() {
      if (!owner) return;
      track('discard');
      if (owner.form) restore(owner.form);
      else owner.onReset?.();
      clear();
    },
    canNavigate: () => !owner,
    get isDirty() {
      return !!owner;
    },
  };

  function check(event) {
    const form = event.target.form;
    if (restoring || !form || !snapshots.has(form)) return;
    if (changed(form)) {
      const label = document.querySelector(`[data-kotbo-unsaved="${CSS.escape(form.id)}"]`)?.dataset.subtitle;
      owner = { id: form.id, label: label || form.getAttribute('aria-label') || '', form };
      render();
    } else if (owner?.form === form) {
      clear();
    }
  }

  document.addEventListener('input', check);
  document.addEventListener('change', check);
  document.addEventListener('reset', (event) => setTimeout(() => check({ target: { form: event.target } })));

  document.addEventListener('submit', (event) => {
    if (owner?.form !== event.target) return;
    saving = true;
    render();
  });

  document.addEventListener('click', (event) => {
    if (event.target.closest('[data-kotbo-unsaved-save]')) window.kotboUnsaved.save();
    else if (event.target.closest('[data-kotbo-unsaved-reset]')) {
      const bar = event.target.closest('[data-kotbo-unsaved]');
      window.kotboUnsaved.reset();
      // Une barre forcée par `visible` sans registre : l'application écoute ce clic.
      bar.dispatchEvent(new CustomEvent('kotbo:unsaved-reset', { bubbles: true }));
    }
  });

  /* ── Actualisation et htmx ──────────────────────────────── */

  window.kotboBusy = (button, busy) => {
    button.setAttribute('aria-busy', busy);
    button.querySelector('.kotbo-refresh-btn__icon')?.classList.toggle('kotbo-refresh-btn__icon--spin', busy);
  };

  document.addEventListener('htmx:beforeRequest', (event) => {
    const elt = event.detail.elt;
    if (elt.matches?.('.kotbo-refresh-btn')) window.kotboBusy(elt, true);
  });

  document.addEventListener('htmx:afterRequest', (event) => {
    const { elt, successful } = event.detail;
    if (elt.matches?.('.kotbo-refresh-btn')) window.kotboBusy(elt, false);
    const modal = elt.closest?.('[data-kotbo-confirm]');
    if (modal && elt.matches('form')) {
      if (successful) confirmClose(modal);
      else confirmBusy(elt, false);
    }
    if (owner?.form && owner.form === elt) {
      if (successful) saved();
      else failed();
    }
  });

  /* ── HTML présent au chargement ou injecté ensuite ──────── */

  function scan() {
    flashes();
    for (const bar of document.querySelectorAll('[data-kotbo-unsaved]')) {
      const form = bar.dataset.kotboUnsaved && document.getElementById(bar.dataset.kotboUnsaved);
      if (form && !snapshots.has(form)) snapshot(form);
    }
    if (owner?.form && !owner.form.isConnected) clear();
  }

  let queued = false;
  function start() {
    scan();
    new MutationObserver(() => {
      if (queued) return;
      queued = true;
      queueMicrotask(() => { queued = false; scan(); });
    }).observe(document.body, { childList: true, subtree: true });
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start);
  else start();
})();

// Navigation et mise en page : menu, popovers, feuilles, coque du dashboard et coque téléphone.
;(() => {
  const phone = window.matchMedia('(max-width: 767px)');
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
  const systemDark = window.matchMedia('(prefers-color-scheme: dark)');
  const FOCUSABLE = 'a[href], button:not([disabled]), input:not([type="hidden"]):not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
  const $ = (selector, root = document) => root.querySelector(selector);
  const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];
  const visible = (el) => el.getClientRects().length > 0;
  const show = (el, on) => { if (el) el.style.display = on ? '' : 'none'; };
  const emit = (el, name, detail) => el.dispatchEvent(new CustomEvent(name, { bubbles: true, cancelable: true, detail }));
  const store = {
    get(key) { try { return localStorage.getItem(key); } catch { return null; } },
    set(key, value) { try { if (value === null) localStorage.removeItem(key); else localStorage.setItem(key, value); } catch { /* stockage indisponible */ } },
  };
  const normalize = (text) => text.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase();

  // ── Menu d'actions ──
  let menu = null; // { list, trigger, home }

  function placeMenu() {
    const { list, trigger } = menu;
    const rect = trigger.getBoundingClientRect();
    const height = list.offsetHeight;
    const above = rect.bottom + 8 + height > innerHeight && rect.top - 8 - height > 0;
    const left = Math.max(8, Math.min(rect.right - 256, innerWidth - 264));
    Object.assign(list.style, { width: '256px', left: `${left}px`, top: `${above ? rect.top - 8 - height : rect.bottom + 8}px` });
  }

  function openMenu(trigger, focus) {
    closeMenu(false);
    const home = trigger.parentElement;
    const list = $('[role="menu"]', home);
    menu = { list, trigger, home };
    document.body.append(list);
    list.hidden = false;
    trigger.setAttribute('aria-expanded', 'true');
    placeMenu();
    const items = $$('[role="menuitem"]', list);
    if (focus) (focus === 'last' ? items.at(-1) : items[0])?.focus();
  }

  function closeMenu(restore = true) {
    if (!menu) return;
    const { list, trigger, home } = menu;
    menu = null;
    list.hidden = true;
    if (home.isConnected) home.append(list);
    else list.remove();
    trigger.setAttribute('aria-expanded', 'false');
    if (restore) trigger.focus();
  }

  // ── Popover adaptatif ──
  let popover = null; // { root, trigger, host, sheet }

  function placePopover() {
    if (!popover || popover.sheet) return;
    const panel = popover.host.firstElementChild;
    const rect = popover.trigger.getBoundingClientRect();
    panel.style.position = 'fixed';
    panel.style.maxHeight = `${innerHeight - 16}px`;
    const { offsetWidth: width, offsetHeight: height } = panel;
    const above = innerHeight - rect.bottom - 16 < height && rect.top > innerHeight - rect.bottom;
    const top = above ? rect.top - 8 - height : rect.bottom + 8;
    const left = popover.root.dataset.align === 'start' ? rect.left : rect.right - width;
    panel.style.top = `${Math.max(8, Math.min(top, innerHeight - 8 - height))}px`;
    panel.style.left = `${Math.max(8, Math.min(left, innerWidth - 8 - width))}px`;
  }

  function openPopover(trigger) {
    const root = trigger.closest('[data-kotbo-popover]');
    const id = root.dataset.kotboPopover;
    const host = document.getElementById(id);
    const sheet = phone.matches ? document.getElementById(`${id}-sheet`) : null;
    popover = { root, trigger, host, sheet, content: $('[data-kotbo-popover-content]', host) };
    trigger.setAttribute('aria-expanded', 'true');
    $('.kotbo-adaptive-popover__chevron', trigger)?.classList.add('kotbo-adaptive-popover__chevron--open');
    if (sheet) {
      $('.kotbo-sheet__body', sheet).append(popover.content);
      openModal(id + '-sheet', trigger);
    } else {
      host.hidden = false;
      placePopover();
      host.firstElementChild.focus({ preventScroll: true });
    }
  }

  function closePopover(restore = true) {
    if (!popover) return;
    const { trigger, host, sheet, content } = popover;
    popover = null;
    if (sheet && !sheet.hidden) $('.kotbo-sheet__close', sheet).click();
    host.firstElementChild.append(content);
    host.hidden = true;
    trigger.setAttribute('aria-expanded', 'false');
    $('.kotbo-adaptive-popover__chevron', trigger)?.classList.remove('kotbo-adaptive-popover__chevron--open');
    if (restore) trigger.focus();
  }

  /** Passe par le gestionnaire d'ouverture de kotbo.js, qui tient la pile des modales. */
  function openModal(id, from) {
    const opener = document.createElement('button');
    opener.dataset.kotboOpen = id;
    opener.hidden = true;
    opener.focus = () => from?.focus();
    document.body.append(opener);
    opener.click();
    opener.remove();
  }

  // ── Feuilles du bas ──
  const sizes = () => ({ full: innerHeight - 40, half: Math.round(innerHeight * 0.58) });

  function setDetent(sheet, detent) {
    const panel = $('.kotbo-sheet__panel', sheet);
    sheet.dataset.detent = detent;
    panel.classList.remove('kotbo-sheet__panel--dragging');
    panel.style.transform = '';
    panel.style.height = detent === 'half' ? '58dvh' : 'calc(100dvh - 2.5rem)';
    $('.kotbo-sheet__scrim', sheet).classList.toggle('kotbo-sheet__scrim--light', detent === 'half');
  }

  let drag = null;

  function dragStart(x, y, target, time) {
    const panel = target.closest?.('[data-kotbo-sheet] .kotbo-sheet__panel');
    if (!panel || target.closest('input, textarea, select, [contenteditable="true"], [data-no-swipe]')) return;
    const sheet = panel.closest('[data-kotbo-sheet]');
    if ($('.kotbo-sheet--immersive', sheet)) return;
    let scrolled = false;
    for (let up = target; up && up !== panel; up = up.parentElement) if (up.scrollTop > 0) scrolled = true;
    drag = { sheet, panel, x, y, base: panel.offsetHeight, handle: !!target.closest('[data-grab]'), scrolled, claimed: false, last: y, at: time, v: 0, height: 0 };
  }

  function dragMove(x, y, event) {
    if (!drag) return;
    const dx = x - drag.x;
    const dy = y - drag.y;
    if (!drag.claimed) {
      if (Math.hypot(dx, dy) < 6) return;
      const claims = Math.abs(dx) <= Math.abs(dy) && (drag.handle || drag.sheet.dataset.detent === 'half' || (dy > 0 && !drag.scrolled));
      if (!claims) { drag = null; return; }
      drag.claimed = true;
    }
    if (event.cancelable) event.preventDefault();
    drag.v = (y - drag.last) / Math.max(1, event.timeStamp - drag.at);
    drag.last = y;
    drag.at = event.timeStamp;
    const { full, half } = sizes();
    const height = drag.base - dy;
    drag.height = height > full ? full + (height - full) / 5 : Math.max(0, height);
    drag.panel.classList.add('kotbo-sheet__panel--dragging');
    drag.panel.style.height = `${Math.max(drag.height, half)}px`;
    drag.panel.style.transform = `translateY(${Math.max(0, half - drag.height)}px)`;
  }

  function dragEnd(time) {
    if (drag?.claimed) {
      const { full, half } = sizes();
      const goal = drag.height - (time - drag.at > 90 ? 0 : drag.v) * 220;
      const [next] = [['full', full], ['half', half], ['closed', 0]].reduce((a, b) => (Math.abs(b[1] - goal) < Math.abs(a[1] - goal) ? b : a));
      if (next === 'closed') {
        drag.panel.classList.remove('kotbo-sheet__panel--dragging');
        $('.kotbo-sheet__close', drag.sheet).click();
      } else setDetent(drag.sheet, next);
    }
    drag = null;
  }

  document.addEventListener('touchstart', (e) => (e.touches.length === 1 ? dragStart(e.touches[0].clientX, e.touches[0].clientY, e.target, e.timeStamp) : (drag = null)), { passive: true });
  document.addEventListener('touchmove', (e) => dragMove(e.touches[0].clientX, e.touches[0].clientY, e), { passive: false });
  document.addEventListener('touchend', (e) => dragEnd(e.timeStamp));
  document.addEventListener('touchcancel', (e) => dragEnd(e.timeStamp));
  document.addEventListener('pointerdown', (e) => {
    if (e.pointerType === 'mouse' && e.button === 0 && e.target.closest('[data-grab]') && !e.target.closest('button')) dragStart(e.clientX, e.clientY, e.target, e.timeStamp);
  });
  document.addEventListener('pointermove', (e) => e.pointerType === 'mouse' && dragMove(e.clientX, e.clientY, e));
  document.addEventListener('pointerup', (e) => e.pointerType === 'mouse' && dragEnd(e.timeStamp));
  document.addEventListener('focusin', (e) => {
    const sheet = e.target.closest?.('[data-kotbo-sheet]');
    if (!sheet) return;
    if (e.target.matches('[data-kotbo-search]')) searching(sheet, true);
    else if (e.target.matches('input, textarea')) setDetent(sheet, 'full');
  });

  function sheetToggled(sheet) {
    if (!sheet.hidden) {
      setDetent(sheet, sheet.dataset.start);
      $('.kotbo-sheet__body', sheet).scrollTop = 0;
      renderTabs();
      return;
    }
    if (popover?.sheet === sheet) closePopover();
    if ($('[data-kotbo-nav-sheet]', sheet)) searching(sheet, false);
    const query = $('[data-kotbo-editor-search]', sheet);
    if (query) query.value = '';
  }

  // ── Recherche dans la feuille de navigation ──
  function searching(sheet, on) {
    const input = $('[data-kotbo-search]', sheet);
    const panel = $('.kotbo-sheet__panel', sheet);
    $('.kotbo-sheet', sheet).classList.toggle('kotbo-sheet--immersive', on);
    if (!on) {
      input.value = '';
      input.blur();
      panel.style.marginTop = '';
      setDetent(sheet, 'full');
    }
    $('[data-kotbo-searching]', sheet).hidden = !on;
    $('[data-kotbo-browsing]', sheet).hidden = on;
    show($('[data-kotbo-cancel]', sheet), on);
    filterNav(sheet);
    fitViewport();
  }

  function filterNav(sheet) {
    const input = $('[data-kotbo-search]', sheet);
    const needle = normalize(input.value.trim());
    let found = 0;
    for (const row of $$('[data-kotbo-section="results"]', sheet)) {
      const match = !!needle && normalize(row.dataset.search).includes(needle);
      show(row, match);
      found += match;
    }
    $('[data-kotbo-empty]', sheet).hidden = !needle || found > 0;
    show($('[data-kotbo-suggestions]', sheet), found === 0);
    show($('[data-kotbo-clear]', sheet), !!input.value);
  }

  /** Le clavier réduit la fenêtre visuelle : la recherche plein écran s'y cale, la barre se cache. */
  function fitViewport() {
    const vv = window.visualViewport;
    if (!vv) return;
    const panel = $('[data-kotbo-sheet] .kotbo-sheet--immersive .kotbo-sheet__panel');
    if (panel) {
      panel.style.height = `${vv.height}px`;
      panel.style.marginTop = `${vv.offsetTop}px`;
    }
    const keyboard = innerHeight - vv.height > 160;
    for (const bar of $$('[data-kotbo-tabbar]')) {
      bar.classList.toggle('kotbo-tabbar--hidden', keyboard);
      bar.inert = keyboard;
    }
  }
  window.visualViewport?.addEventListener('resize', fitViewport);

  // ── Raccourcis de la barre du bas ──
  const memory = new Map();

  function tabState() {
    const bar = $('[data-kotbo-tabbar]');
    if (!bar) return null;
    const tabs = $$('[data-kotbo-nav]', bar);
    // L'ordre du menu, relevé avant que la barre ne soit réordonnée.
    bar.kotboMenu ??= tabs.map((tab) => tab.dataset.kotboNav);
    const available = bar.kotboMenu;
    const slots = Number(bar.dataset.slots);
    const key = bar.dataset.storage;
    let chosen = memory.get(key);
    if (chosen === undefined) {
      try { chosen = JSON.parse(store.get(key)); } catch { chosen = null; }
    }
    chosen = Array.isArray(chosen) ? [...new Set(chosen.filter((id) => typeof id === 'string'))].slice(0, slots) : null;
    let ids = (chosen ?? []).filter((id) => available.includes(id));
    if (!ids.length) {
      const preferred = JSON.parse(bar.dataset.defaults).filter((id) => available.includes(id));
      ids = [...preferred, ...available.filter((id) => !preferred.includes(id))].slice(0, slots);
    }
    return { bar, tabs, ids, slots, key, custom: chosen !== null };
  }

  function saveTabs(ids) {
    const { key } = tabState();
    memory.set(key, ids);
    store.set(key, ids && JSON.stringify(ids));
    renderTabs();
    emit(document.body, 'kotbo:tabs', { ids });
  }

  /** Déplace les nœuds dans l'ordre choisi sans toucher à ceux déjà en place (le focus y reste). */
  function order(parent, nodes, before = null) {
    let next = before;
    for (const node of [...nodes].reverse()) {
      if (node.nextSibling !== next || node.parentNode !== parent) parent.insertBefore(node, next);
      next = node;
    }
  }

  function renderTabs() {
    const state = tabState();
    if (!state) return;
    const { bar, tabs, ids, slots, custom } = state;
    const byId = (nodes, attr) => ids.map((id) => nodes.find((n) => n.getAttribute(attr) === id)).filter(Boolean);
    for (const tab of tabs) show(tab, ids.includes(tab.dataset.kotboNav));
    order(bar, byId(tabs, 'data-kotbo-nav'), $('[data-kotbo-more]', bar));

    const editor = $('[data-kotbo-editor]');
    if (!editor) return;
    for (const [attr, parent, before] of [['data-kotbo-preview', '.kotbo-ed__preview', '.kotbo-ed__tab--fixed'], ['data-kotbo-slot', '.kotbo-ed__slots', null]]) {
      const nodes = $$(`[${attr}]`, editor);
      for (const node of nodes) show(node, ids.includes(node.getAttribute(attr)));
      order($(parent, editor), byId(nodes, attr), before && $(before, editor));
    }
    for (const slot of $$('[data-kotbo-slot]', editor)) {
      const index = ids.indexOf(slot.dataset.kotboSlot);
      $('[data-kotbo-move="-1"]', slot).disabled = index === 0;
      $('[data-kotbo-move="1"]', slot).disabled = index === ids.length - 1;
      $('[data-kotbo-remove]', slot).disabled = ids.length <= 1;
    }
    $('[data-kotbo-count]', editor).textContent = `${ids.length}/${slots}`;
    show($('[data-kotbo-reset]', editor.closest('[data-kotbo-sheet]')), custom);
    $('[data-kotbo-full]', editor).hidden = ids.length < slots;
    $('[data-kotbo-adding]', editor).hidden = ids.length >= slots;
    const needle = normalize($('[data-kotbo-editor-search]', editor).value.trim());
    let found = 0;
    for (const row of $$('[data-kotbo-candidate]', editor)) {
      const match = !ids.includes(row.dataset.kotboCandidate) && normalize(row.dataset.search).includes(needle);
      show(row, match);
      found += match;
    }
    for (const group of $$('[data-kotbo-group]', editor)) show(group, $$('[data-kotbo-candidate]', group).some((row) => row.style.display !== 'none'));
    $('[data-kotbo-empty]', editor).hidden = !needle || found > 0;
  }

  function editTabs(button) {
    const { ids } = tabState();
    if (button.matches('[data-kotbo-reset]')) return saveTabs(null);
    const added = button.closest('[data-kotbo-candidate]')?.dataset.kotboCandidate;
    if (added) {
      $('[data-kotbo-editor-search]').value = '';
      saveTabs([...ids, added]);
      return $(`[data-kotbo-slot="${CSS.escape(added)}"] button:not(:disabled)`)?.focus();
    }
    const id = button.closest('[data-kotbo-slot]').dataset.kotboSlot;
    if (button.matches('[data-kotbo-remove]')) {
      saveTabs(ids.filter((other) => other !== id));
      return $('[data-kotbo-editor] [data-kotbo-slot]:not([style*="none"]) [data-kotbo-remove]')?.focus();
    }
    const from = ids.indexOf(id);
    const to = from + Number(button.dataset.kotboMove);
    const next = [...ids];
    [next[from], next[to]] = [next[to], next[from]];
    saveTabs(next);
    if (button.disabled) $('button:not(:disabled)', button.parentElement)?.focus();
    else button.focus();
  }

  // Appui long sur la barre : éditeur ; le toucher qui le termine ne navigue pas.
  let press = null;
  let pressed = false;
  const cancelPress = () => { clearTimeout(press?.timer); press = null; };
  document.addEventListener('pointerdown', (e) => {
    pressed = false;
    const bar = e.target.closest('[data-kotbo-tabbar][data-editable="true"]');
    if (!bar || e.pointerType === 'mouse') return;
    cancelPress();
    press = {
      x: e.clientX,
      y: e.clientY,
      timer: setTimeout(() => {
        pressed = true;
        navigator.vibrate?.(12);
        openModal('kotbo-tabs-sheet', $('[data-kotbo-more]', bar));
      }, 500),
    };
  });
  document.addEventListener('pointermove', (e) => press && Math.hypot(e.clientX - press.x, e.clientY - press.y) > 10 && cancelPress());
  document.addEventListener('pointerup', cancelPress);
  document.addEventListener('pointercancel', cancelPress);
  document.addEventListener('contextmenu', (e) => e.target.closest('[data-kotbo-tabbar][data-editable="true"]') && e.preventDefault());

  // ── Coque du dashboard ──
  function setCollapsed(shell, collapsed) {
    shell.classList.toggle('kotbo-dash-shell--collapsed', collapsed);
    hideTip();
    for (const button of $$('[data-kotbo-collapse]', shell)) {
      const foot = button.classList.contains('kotbo-dash-collapse-foot-btn');
      const label = `${collapsed ? 'Déplier' : 'Replier'} ${foot ? 'le menu' : 'la barre latérale'}`;
      button.setAttribute('aria-label', label);
      if (foot) button.dataset.kotboTip = label;
      else button.setAttribute('aria-expanded', !collapsed);
      $('svg', button).style.transform = collapsed ? 'scaleX(-1)' : '';
    }
    for (const item of $$('.kotbo-dash-sidebar-nav [data-kotbo-tip]', shell)) {
      if (collapsed) item.setAttribute('aria-label', item.dataset.kotboTip);
      else item.removeAttribute('aria-label');
    }
    for (const dot of $$('.kotbo-dash-nav-dot', shell)) dot.hidden = !collapsed;
  }

  let tip = null;
  function hideTip() {
    tip?.remove();
    tip = null;
  }
  function showTip(target) {
    hideTip();
    if (!target.closest('.kotbo-dash-shell--collapsed')) return;
    const rect = target.getBoundingClientRect();
    tip = document.createElement('div');
    tip.className = 'kotbo-dash-rail-tooltip';
    tip.setAttribute('role', 'tooltip');
    tip.textContent = target.dataset.kotboTip;
    tip.style.top = `${rect.top + rect.height / 2}px`;
    document.body.append(tip);
  }
  const tipFrom = (e) => e.target.closest?.('.kotbo-dash-sidebar [data-kotbo-tip]');
  document.addEventListener('mouseover', (e) => { const t = tipFrom(e); if (t && !t.contains(e.relatedTarget)) showTip(t); });
  document.addEventListener('mouseout', (e) => { const t = tipFrom(e); if (t && !t.contains(e.relatedTarget)) hideTip(); });
  document.addEventListener('focusin', (e) => { const t = tipFrom(e); if (t && t.matches(':focus-visible')) showTip(t); });
  document.addEventListener('focusout', (e) => tipFrom(e) && hideTip());

  function drawer(open) {
    const sidebar = document.getElementById('kotbo-dash-sidebar');
    if (!sidebar || sidebar.classList.contains('kotbo-dash-sidebar--open') === open) return false;
    sidebar.classList.toggle('kotbo-dash-sidebar--open', open);
    $('[data-kotbo-menu]')?.setAttribute('aria-expanded', open);
    $('.kotbo-dash-backdrop')?.remove();
    if (open) {
      const backdrop = document.createElement('div');
      backdrop.className = 'kotbo-dash-backdrop';
      backdrop.setAttribute('role', 'presentation');
      sidebar.before(backdrop);
      requestAnimationFrame(() => $('.kotbo-dash-sidebar-close', sidebar)?.focus());
    }
    return true;
  }

  function account(open) {
    const button = $('[data-kotbo-account]');
    if (!button || button.getAttribute('aria-expanded') === String(open)) return false;
    button.setAttribute('aria-expanded', open);
    button.nextElementSibling.hidden = !open;
    return true;
  }

  // ── Thème ──
  const THEME_KEY = 'kotbo_theme';
  let theme = null;
  function applyTheme(mode) {
    theme = mode;
    const root = document.documentElement;
    if (mode === 'auto') root.removeAttribute('data-theme');
    else root.setAttribute('data-theme', mode);
    root.classList.toggle('dark', mode === 'dark' || (mode === 'auto' && systemDark.matches));
    for (const button of $$('[data-kotbo-theme-set]')) {
      const on = button.dataset.kotboThemeSet === mode;
      button.setAttribute('aria-pressed', on);
      if (button.closest('.kotbo-ac__segmented')) button.classList.toggle('kotbo-ac__segment--on', on);
    }
  }
  systemDark.addEventListener('change', () => theme === 'auto' && applyTheme('auto'));

  // ── Segmented glissant ──
  function selectSlide(button) {
    const group = button.closest('[data-kotbo-sliding]');
    const buttons = $$('[role="radio"]', group);
    const index = buttons.indexOf(button);
    const changed = button.getAttribute('aria-checked') !== 'true';
    buttons.forEach((other, i) => {
      other.setAttribute('aria-checked', i === index);
      other.tabIndex = i === index ? 0 : -1;
    });
    const thumb = $('[data-kotbo-thumb]', group);
    if (reduced.matches) thumb.style.transition = 'none';
    thumb.style.visibility = '';
    thumb.style.transform = `translateX(${index * 100}%)`;
    if (!changed) return;
    const input = group.nextElementSibling;
    if (input?.type === 'hidden') {
      input.value = button.dataset.value;
      input.dispatchEvent(new Event('change', { bubbles: true }));
    }
    emit(group, 'kotbo:change', { value: button.dataset.value });
  }

  // ── Événements ──
  document.addEventListener('click', (event) => {
    const t = event.target;
    if (pressed && t.closest('[data-kotbo-tabbar]')) {
      pressed = false;
      event.preventDefault();
      event.stopPropagation();
      return;
    }

    const actions = t.closest('[data-kotbo-actions-trigger]');
    if (actions) return menu?.trigger === actions ? closeMenu() : openMenu(actions);
    const item = t.closest('.kotbo-menu__item');
    if (item && menu) {
      const { trigger } = menu;
      closeMenu();
      if (item.dataset.kotboValue !== undefined) emit(trigger, 'kotbo:select', { value: item.dataset.kotboValue });
      return;
    }
    if (menu && !menu.list.contains(t)) closeMenu(false);

    const popTrigger = t.closest('[data-kotbo-popover-trigger]');
    if (popTrigger) {
      const same = popover?.trigger === popTrigger;
      closePopover(false);
      return same ? undefined : openPopover(popTrigger);
    }
    if (popover && t.closest('[data-kotbo-dismiss]')) return closePopover();

    const collapse = t.closest('[data-kotbo-collapse]');
    if (collapse) {
      const shell = collapse.closest('[data-kotbo-shell]');
      const collapsed = !shell.classList.contains('kotbo-dash-shell--collapsed');
      store.set(shell.dataset.storage, collapsed ? '1' : '0');
      return setCollapsed(shell, collapsed);
    }
    if (t.closest('[data-kotbo-menu]')) return drawer(!$('#dash-sidebar').classList.contains('kotbo-dash-sidebar--open'));
    if (t.closest('[data-kotbo-drawer-close], .kotbo-dash-backdrop')) {
      drawer(false);
      return $('[data-kotbo-menu]')?.focus();
    }
    if (t.closest('[data-kotbo-account]')) return account($('[data-kotbo-account]').getAttribute('aria-expanded') !== 'true');
    if (!t.closest('.dash-user-menu')) account(false);

    const themeButton = t.closest('[data-kotbo-theme-set]');
    if (themeButton) {
      const mode = themeButton.dataset.kotboThemeSet;
      store.set(THEME_KEY, mode);
      applyTheme(mode);
      return emit(themeButton, 'kotbo:theme', { mode });
    }

    const slide = t.closest('[data-kotbo-sliding] [role="radio"]');
    if (slide) return selectSlide(slide);

    const grabber = t.closest('[data-kotbo-grabber]');
    if (grabber) {
      const sheet = grabber.closest('[data-kotbo-sheet]');
      return setDetent(sheet, sheet.dataset.detent === 'full' ? 'half' : 'full');
    }
    const swap = t.closest('[data-kotbo-switch]');
    if (swap) {
      const from = $(`[data-kotbo-sheet]:not([hidden]) .kotbo-sheet__close`);
      const back = swap.closest('#kotbo-nav-sheet') ? $('[data-kotbo-more]') : $('.kotbo-topbar__avatar');
      from?.click();
      return openModal(swap.dataset.kotboSwitch, back);
    }

    const editing = t.closest('[data-kotbo-add], [data-kotbo-remove], [data-kotbo-move], [data-kotbo-reset]');
    if (editing) return editTabs(editing);
    const sheet = t.closest('[data-kotbo-sheet]');
    if (t.closest('[data-kotbo-cancel]')) return searching(sheet, false);
    if (t.closest('[data-kotbo-clear]')) {
      const input = $('[data-kotbo-search]', sheet);
      input.value = '';
      input.focus();
      return filterNav(sheet);
    }
    const space = t.closest('[data-kotbo-space]');
    if (space) {
      const expand = space.getAttribute('aria-expanded') !== 'true';
      for (const other of $$('[data-kotbo-space]', sheet)) {
        const on = expand && other === space;
        other.setAttribute('aria-expanded', on);
        $('.kotbo-ns__chevron', other).classList.toggle('kotbo-ns__chevron--open', on);
        document.getElementById(other.getAttribute('aria-controls')).hidden = !on;
      }
      return;
    }
    const pin = t.closest('[data-kotbo-pin]');
    if (pin) {
      const id = pin.dataset.kotboPin;
      const on = pin.getAttribute('aria-pressed') !== 'true';
      for (const other of $$(`[data-kotbo-pin="${CSS.escape(id)}"]`, sheet)) {
        other.setAttribute('aria-pressed', on);
        other.classList.toggle('kotbo-ns__pin--on', on);
      }
      for (const row of $$(`[data-kotbo-section="pinned"][data-kotbo-item="${CSS.escape(id)}"]`, sheet)) show(row, on);
      $('[data-kotbo-pinned]', sheet).hidden = !$('[data-kotbo-pinned] .kotbo-ns__pin--on', sheet);
      return emit(pin, 'kotbo:pin', { id, pinned: on });
    }
    const nav = t.closest('[data-kotbo-nav]');
    if (nav) {
      if (nav.getAttribute('aria-current') === 'page') {
        event.preventDefault();
        scrollTo({ top: 0, behavior: reduced.matches ? 'auto' : 'smooth' });
      } else emit(nav, 'kotbo:navigate', { id: nav.dataset.kotboNav });
      if (sheet) $('.kotbo-sheet__close', sheet).click();
    }
  });

  document.addEventListener('pointerdown', (e) => {
    if (menu && !menu.list.contains(e.target) && !menu.trigger.contains(e.target)) closeMenu(false);
    if (popover && !popover.sheet) {
      const path = e.composedPath();
      if (!path.includes(popover.host) && !path.includes(popover.root)) closePopover(false);
    }
  });

  document.addEventListener('input', (e) => {
    if (e.target.matches('[data-kotbo-search]')) filterNav(e.target.closest('[data-kotbo-sheet]'));
    else if (e.target.matches('[data-kotbo-editor-search]')) renderTabs();
  });

  // En capture : un menu ou un popover ouvert dans une modale consomme Échap avant elle.
  document.addEventListener('keydown', (event) => {
    const { key, target } = event;
    const eat = () => { event.preventDefault(); event.stopPropagation(); };

    if (menu) {
      const items = $$('[role="menuitem"]', menu.list);
      const index = items.indexOf(document.activeElement);
      const to = { ArrowDown: (index + 1) % items.length, ArrowUp: (Math.max(index, 0) - 1 + items.length) % items.length, Home: 0, End: items.length - 1 }[key];
      if (to !== undefined) { eat(); return items[to]?.focus(); }
      if (key === 'Escape') { eat(); return closeMenu(); }
      // Le focus revient au bouton avant que Tab n'avance : le menu est en fin de <body>.
      if (key === 'Tab') return closeMenu();
    }
    const actions = target.closest?.('[data-kotbo-actions-trigger]');
    if (actions && (key === 'ArrowDown' || key === 'ArrowUp')) { eat(); return openMenu(actions, key === 'ArrowUp' ? 'last' : 'first'); }

    if (key === 'Escape') {
      if (popover && !popover.sheet) { eat(); return closePopover(); }
      if (account(false)) { eat(); return $('[data-kotbo-account]').focus(); }
      if (drawer(false)) { eat(); return $('[data-kotbo-menu]')?.focus(); }
    }

    const slide = target.closest?.('[data-kotbo-sliding] [role="radio"]');
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[key];
    if (slide && step) {
      eat();
      const buttons = $$('[role="radio"]', slide.parentElement);
      const next = buttons[(buttons.indexOf(slide) + step + buttons.length) % buttons.length];
      next.focus();
      return selectSlide(next);
    }

    if (key === 'Enter' && target.matches?.('[data-kotbo-search]')) {
      eat();
      return $$('[data-kotbo-section="results"]', target.closest('[data-kotbo-sheet]')).find(visible)?.querySelector('.kotbo-ns__row').click();
    }
    // Les feuilles ont des éléments masqués : le piège du focus ne doit compter que les visibles.
    const sheet = key === 'Tab' && target.closest?.('[data-kotbo-sheet]');
    if (sheet) {
      const items = $$(FOCUSABLE, sheet).filter(visible);
      const edge = event.shiftKey ? items[0] : items.at(-1);
      event.stopPropagation();
      if (target === edge || (event.shiftKey && target.matches('.kotbo-sheet__panel'))) {
        event.preventDefault();
        (event.shiftKey ? items.at(-1) : items[0])?.focus();
      }
    }
  }, true);

  addEventListener('resize', () => { closeMenu(false); placePopover(); });
  addEventListener('scroll', () => { if (menu) placeMenu(); placePopover(); }, true);

  // La barre du haut se cache à la descente et revient à la remontée.
  let lastY = scrollY;
  addEventListener('scroll', () => {
    const y = scrollY;
    const bar = $('.kotbo-topbar');
    if (!bar) return;
    if (Math.abs(y - lastY) > 6 || y <= 72) {
      const hidden = y > 72 && y > lastY;
      bar.classList.toggle('kotbo-topbar--hidden', hidden);
      if (phone.matches) document.documentElement.style.setProperty('--app-navbar-height', hidden ? 'env(safe-area-inset-top, 0px)' : 'calc(3.25rem + env(safe-area-inset-top, 0px))');
      lastY = y;
    }
  }, { passive: true });

  phone.addEventListener('change', () => {
    closePopover(false);
    for (const sheet of $$('[data-kotbo-sheet]:not([hidden])')) $('.kotbo-sheet__close', sheet).click();
    if (!phone.matches) document.documentElement.style.removeProperty('--app-navbar-height');
  });

  // ── Initialisation, y compris du HTML injecté après coup ──
  const ready = new WeakSet();
  const once = (selector, run) => {
    for (const el of $$(selector)) if (!ready.has(el)) { ready.add(el); run(el); }
  };

  function init() {
    once('[data-kotbo-shell]', (shell) => {
      setCollapsed(shell, store.get(shell.dataset.storage) === '1');
      const fallback = shell.dataset.themeDefault;
      if (fallback) applyTheme(store.get(THEME_KEY) ?? fallback);
    });
    once('[data-kotbo-tabbar]', renderTabs);
    once('[data-kotbo-halo]', (halo) => {
      if (!reduced.matches) halo.animate([{ opacity: 0.55, transform: 'scale(1)' }, { opacity: 0.9, transform: 'scale(1.12)' }], { duration: 2500, iterations: Infinity, direction: 'alternate', easing: 'ease-in-out' });
    });
  }

  new MutationObserver((records) => {
    for (const record of records) {
      if (record.type === 'attributes' && record.target.matches('[data-kotbo-sheet]')) {
        sheetToggled(record.target);
        const more = $('[data-kotbo-more]');
        if (more) {
          const open = !document.getElementById('kotbo-nav-sheet')?.hidden;
          more.setAttribute('aria-expanded', open);
          more.classList.toggle('kotbo-tabbar__tab--active', open);
        }
      }
    }
    if (records.some((r) => r.addedNodes.length)) init();
  }).observe(document.documentElement, { subtree: true, childList: true, attributes: true, attributeFilter: ['hidden'] });
  init();
})();

;// Composants d'analyse : tuiles-onglets, classements et carte graphique. Délégation sur `document`.
(() => {
  const PAGE = 50;
  const locale = () => document.documentElement.lang || 'fr';
  const emit = (target, name, detail) => target.dispatchEvent(new CustomEvent(name, { bubbles: true, detail }));
  const press = (button, pressed) => button.setAttribute('aria-pressed', pressed);

  function el(tag, attrs = {}, ...children) {
    const node = document.createElement(tag);
    for (const [key, value] of Object.entries(attrs)) if (value != null) node.setAttribute(key, value);
    node.append(...children);
    return node;
  }

  // --- Tuiles-onglets ---

  function selectMetric(tab, focus) {
    for (const other of tab.parentElement.querySelectorAll('[role="radio"]')) {
      const selected = other === tab;
      other.setAttribute('aria-checked', selected);
      other.tabIndex = selected ? 0 : -1;
      const color = selected ? other.dataset.color : 'var(--series-neutral, #8a9bb0)';
      const line = other.querySelector('.kotbo-sparkline polyline');
      const area = other.querySelector('.kotbo-sparkline path');
      if (line) line.style.stroke = color;
      if (area) area.style.fill = color;
    }
    if (focus) tab.focus();
    emit(tab, 'kotbo:metric-change', { id: tab.dataset.kotboMetric });
  }

  // --- Classements ---

  function paginate(modal, page) {
    const query = modal.querySelector('[data-kotbo-top-search]').value.trim().toLowerCase();
    const rows = [...modal.querySelectorAll('.kotbo-top-rows > li')];
    const found = rows.filter((row) => row.dataset.name.toLowerCase().includes(query));
    const pages = Math.max(1, Math.ceil(found.length / PAGE));
    page = Math.min(pages, Math.max(1, page));
    const shown = new Set(found.slice((page - 1) * PAGE, page * PAGE));
    for (const row of rows) row.hidden = !shown.has(row);
    modal.dataset.page = page;
    modal.querySelector('[data-kotbo-top-empty]').hidden = found.length > 0;
    modal.querySelector('[data-kotbo-pager]').hidden = pages < 2;
    modal.querySelector('.kotbo-top-modal-page').textContent = `${page} / ${pages}`;
    modal.querySelector('[data-kotbo-page="-1"]').disabled = page <= 1;
    modal.querySelector('[data-kotbo-page="1"]').disabled = page >= pages;
  }

  // --- Carte graphique ---

  const cards = new WeakMap();
  const isNumber = (v) => typeof v === 'number' && Number.isFinite(v);
  const round = (v) => Math.round(v * 10) / 10;
  const number = (v) => v.toLocaleString(locale());
  const formatter = (metric) => (v) => `${number(v)}${metric.unit ? ` ${metric.unit}` : ''}`;
  const pad = (n) => new Array(Math.max(0, n)).fill(null);
  const shortDate = (key) => new Date(`${key}T12:00:00Z`).toLocaleDateString(locale(), { day: 'numeric', month: 'short' });

  function movingAverage(values, size) {
    return values.map((_, i) => {
      const slice = values.slice(Math.max(0, i - size + 1), i + 1).filter(isNumber);
      return slice.length ? round(slice.reduce((s, v) => s + v, 0) / slice.length) : null;
    });
  }

  function trendPct(values) {
    if (values.length < 4) return null;
    const n = Math.min(7, Math.floor(values.length / 2));
    const mean = (slice) => slice.reduce((s, v) => s + v, 0) / n;
    const first = mean(values.slice(0, n));
    const last = mean(values.slice(-n));
    if (first === 0) return last === 0 ? 0 : null;
    return ((last - first) / first) * 100;
  }

  function fmtDelta(delta) {
    if (delta === null) return 'nouveau';
    const rounded = round(delta);
    if (rounded === 0) return '=';
    return `${rounded > 0 ? '+' : '−'}${Math.abs(rounded).toLocaleString(locale(), { maximumFractionDigits: 1 })} %`;
  }

  const canForecast = (metric) => metric.can_forecast !== false && (Boolean(metric.forecast) || metric.values.filter(isNumber).length >= 2);

  function projectionOf(metric) {
    if (metric.forecast) return { ...metric.forecast, labels: metric.forecast.labels ?? metric.forecast.dates.map(shortDate) };
    const [before, last] = metric.values.filter(isNumber).slice(-2);
    const step = (last - before) * 0.5;
    return { labels: ['+1', '+2', '+3'], values: [1, 2, 3].map((k) => Math.max(0, round(last + step * k))) };
  }

  // Même composition que `AnalyticsChartCard.svelte`.
  function seriesOf({ spec, state }, metric) {
    const projection = state.forecast && state.view !== 'bar' && canForecast(metric) ? projectionOf(metric) : null;
    const extend = (values) => (projection ? [...values, ...pad(projection.values.length)] : values);
    const series = {
      labels: projection ? [...spec.labels, ...projection.labels] : spec.labels,
      mode: state.view === 'bar' ? 'bar' : 'line',
      main: { label: metric.label, color: metric.color ?? 'var(--series-1, #2a78d6)', values: extend(metric.values) },
      previous: {},
      smoothed: {},
      projection: {},
      stacks: [],
      markers: spec.markers,
      unit: metric.unit || '',
    };
    if (state.compare && metric.previous_values?.length) series.previous = { label: 'Période précédente', values: extend(metric.previous_values) };
    if (state.smooth && state.view !== 'bar') series.smoothed = { label: 'Moyenne mobile', values: extend(movingAverage(metric.values, spec.window)) };
    if (projection) {
      const last = metric.values.at(-1) ?? 0;
      const lead = pad(metric.values.length - 1);
      const join = (values) => (values ? [...lead, last, ...values] : undefined);
      series.projection = { label: 'Prévision', values: join(projection.values), low: join(projection.low), high: join(projection.high) };
    }
    return series;
  }

  function table(columns, labels, format, props = {}) {
    const head = el('tr', {}, el('th', { scope: 'col' }, 'Période'), ...columns.map((c) => el('th', { scope: 'col', class: 'kotbo-num' }, c.label)));
    const rows = labels.map((label, i) =>
      el('tr', {}, el('th', { scope: 'row' }, label), ...columns.map((c) => el('td', { class: c.muted ? 'kotbo-num kotbo-chart-card__muted' : 'kotbo-num' }, isNumber(c.values[i]) ? format(c.values[i]) : props.missing ?? ''))),
    );
    return el('table', props.class ? { class: props.class } : {}, ...(props.caption ? [el('caption', {}, props.caption)] : []), el('thead', {}, head), el('tbody', {}, ...rows));
  }

  function drawPlot(card, data, metric) {
    const { spec, state } = data;
    const plot = card.querySelector('[data-kotbo-plot]');
    const custom = !['line', 'bar', 'table'].includes(state.view);
    const serverTable = card.querySelector('[data-kotbo-table]');
    if (serverTable) serverTable.hidden = state.view !== 'table';
    for (const view of card.querySelectorAll('[data-kotbo-custom] [data-kotbo-view]')) view.hidden = view.dataset.kotboView !== state.view;
    plot.hidden = custom || (state.view === 'table' && Boolean(serverTable));
    if (plot.hidden) return plot.replaceChildren();

    if (state.view === 'table') {
      const columns = [{ label: metric.label, values: metric.values }];
      if (state.compare && metric.previous_values) columns.push({ label: 'Période préc.', values: metric.previous_values, muted: true });
      return plot.replaceChildren(el('div', { class: 'kotbo-table-wrap kotbo-chart-card__table-wrap' }, table(columns, spec.labels, formatter(metric), { class: 'kotbo-data-table', missing: 'N/A' })));
    }
    const series = seriesOf(data, metric);
    const canvas = el('canvas', { 'aria-hidden': 'true', 'data-kotbo-series': JSON.stringify(series) });
    const columns = [series.main, series.previous, series.smoothed, series.projection].filter((c) => c.values);
    plot.replaceChildren(
      el('div', { class: 'kotbo-chart-container', 'data-kotbo-style': `height: ${spec.height}px` }, canvas),
      el('div', { class: 'kotbo-sr-only' }, table(columns, series.labels, formatter(metric), { caption: metric.label })),
    );
    window.kotboCharts?.(plot);
  }

  function drawFacts(card, { spec }, metric) {
    if (spec.facts) return;
    const list = card.querySelector('.kotbo-facts');
    const format = formatter(metric);
    const valid = metric.values.map((v, i) => ({ v, i })).filter((x) => isNumber(x.v));
    list.hidden = !valid.length;
    if (!valid.length) return list.replaceChildren();
    const total = valid.reduce((s, x) => s + x.v, 0);
    const average = round(total / valid.length);
    const peak = valid.reduce((a, b) => (b.v > a.v ? b : a));
    const low = valid.reduce((a, b) => (b.v < a.v ? b : a));
    const sum = (metric.aggregate ?? 'sum') === 'sum';
    const trend = trendPct(valid.map((x) => x.v));
    const facts = [{ label: sum ? 'Total' : 'Moyenne', value: format(sum ? total : average) }];
    if (sum) facts.push({ label: 'Moyenne', value: format(average) });
    facts.push({ label: 'Pic', value: format(peak.v), sub: spec.labels[peak.i] });
    if (!sum) facts.push({ label: 'Minimum', value: format(low.v), sub: spec.labels[low.i] });
    const tone = trend === null || Math.abs(trend) < 0.05 ? null : (trend > 0) !== Boolean(metric.invert) ? 'success' : 'error';
    facts.push({ label: 'Tendance', value: fmtDelta(trend), sub: 'vs début', tone, title: 'vs début' });
    list.replaceChildren(
      ...facts.map((fact) =>
        el('div', { class: 'kotbo-facts__item' },
          el('dt', { title: fact.title }, fact.label),
          el('dd', { class: fact.tone && `kotbo-facts__val--${fact.tone}` }, fact.value, ...(fact.sub ? [' ', el('span', { class: 'kotbo-facts__sub' }, fact.sub)] : []))),
      ),
    );
  }

  function render(card) {
    const data = cards.get(card);
    const { spec, state } = data;
    const metric = spec.metrics.find((m) => m.id === state.active) ?? spec.metrics[0];
    for (const button of card.querySelectorAll('[data-kotbo-card-view]')) press(button, button.dataset.kotboCardView === state.view);
    for (const node of card.querySelectorAll('[data-kotbo-compare]')) node.hidden = !state.compare;
    if (!metric) return;

    const custom = !['line', 'bar', 'table'].includes(state.view);
    const allowed = canForecast(metric);
    for (const button of card.querySelectorAll('[data-kotbo-layer]')) {
      const layer = button.dataset.kotboLayer;
      if (layer === 'forecast') {
        button.hidden = metric.can_forecast === false;
        button.disabled = custom || state.view !== 'line' || !allowed;
        button.title = allowed ? '' : 'Prévision indisponible sur cette période';
        press(button, state.forecast && allowed);
      } else {
        button.disabled = layer === 'smooth' ? custom || state.view !== 'line' : custom;
        press(button, state[layer]);
      }
    }
    drawPlot(card, data, metric);
    drawFacts(card, data, metric);
  }

  function init(card) {
    if (cards.has(card)) return;
    const spec = JSON.parse(card.dataset.kotboCard);
    const state = { active: spec.active, view: spec.view, compare: spec.compare, smooth: spec.smooth, forecast: spec.forecast };
    if (spec.storageKey) {
      try {
        const saved = JSON.parse(localStorage.getItem(spec.storageKey) ?? '{}');
        const views = [...card.querySelectorAll('[data-kotbo-card-view]:not([disabled])')].map((b) => b.dataset.kotboCardView);
        if (views.includes(saved.view)) state.view = saved.view;
        if (typeof saved.smooth === 'boolean') state.smooth = saved.smooth;
        if (typeof saved.forecast === 'boolean') state.forecast = saved.forecast;
      } catch {
        /* stockage indisponible */
      }
    }
    cards.set(card, { spec, state });
    render(card);
  }

  function change(card, patch) {
    init(card);
    const { spec, state } = cards.get(card);
    Object.assign(state, patch);
    if (spec.storageKey) {
      try {
        localStorage.setItem(spec.storageKey, JSON.stringify({ view: state.view, smooth: state.smooth, forecast: state.forecast }));
      } catch {
        /* stockage indisponible */
      }
    }
    render(card);
  }

  window.kotboAnalytics = (root = document) => {
    if (root.matches?.('[data-kotbo-card]')) init(root);
    for (const card of root.querySelectorAll('[data-kotbo-card]')) init(card);
  };

  document.addEventListener('kotbo:metric-change', (event) => {
    const card = event.target.closest('[data-kotbo-card]');
    if (card) change(card, { active: event.detail.id });
  });

  document.addEventListener('click', (event) => {
    const hit = (selector) => event.target.closest(selector);
    let node;
    if ((node = hit('[data-kotbo-metrics] [role="radio"]'))) return selectMetric(node);

    if ((node = hit('[data-kotbo-card-view]'))) return change(node.closest('[data-kotbo-card]'), { view: node.dataset.kotboCardView });
    if ((node = hit('[data-kotbo-layer]'))) {
      const card = node.closest('[data-kotbo-card]');
      const layer = node.dataset.kotboLayer;
      const pressed = node.getAttribute('aria-pressed') !== 'true';
      change(card, { [layer]: pressed });
      if (layer === 'compare') emit(card, 'kotbo:compare-change', { compare: pressed });
      return;
    }
    if ((node = hit('[data-kotbo-period]'))) {
      for (const other of node.parentElement.children) press(other, other === node);
      return emit(node, 'kotbo:period-change', { value: node.dataset.kotboPeriod });
    }

    if ((node = hit('[data-kotbo-top-view]'))) {
      const list = node.closest('[data-kotbo-top]');
      const view = node.dataset.kotboTopView;
      for (const button of list.querySelectorAll('[data-kotbo-top-view]')) press(button, button === node);
      for (const panel of list.querySelectorAll('[data-kotbo-panel]')) panel.hidden = panel.dataset.kotboPanel !== view;
      return;
    }
    if ((node = hit('[data-kotbo-select]'))) {
      const list = node.closest('[data-kotbo-top]')?.dataset.kotboTop ?? node.closest('[data-kotbo-top-modal]')?.dataset.kotboTopModal;
      return emit(node, 'kotbo:select', { list, id: node.dataset.kotboSelect, name: node.dataset.name, value: Number(node.dataset.value) });
    }
    if ((node = hit('[data-kotbo-top-full]'))) {
      const modal = document.querySelector(`[data-kotbo-top-modal="${CSS.escape(node.dataset.kotboTopFull)}"]`);
      if (!modal) return;
      modal.querySelector('[data-kotbo-top-search]').value = '';
      return paginate(modal, 1);
    }
    if ((node = hit('[data-kotbo-page]'))) {
      const modal = node.closest('[data-kotbo-top-modal]');
      paginate(modal, Number(modal.dataset.page || 1) + Number(node.dataset.kotboPage));
      return modal.querySelector('.kotbo-top-list--modal').scrollIntoView({ block: 'nearest' });
    }
    if ((node = hit('[data-kotbo-export]'))) {
      const rows = node.closest('[data-kotbo-top-modal]').querySelectorAll('.kotbo-top-rows > li');
      const items = [...rows].map((row) => ({ id: row.dataset.id, name: row.dataset.name, value: Number(row.dataset.value) }));
      return emit(node, 'kotbo:export', { list: node.dataset.kotboExport, items });
    }
  });

  document.addEventListener('input', (event) => {
    if (event.target.matches('[data-kotbo-top-search]')) paginate(event.target.closest('[data-kotbo-top-modal]'), 1);
  });

  document.addEventListener('keydown', (event) => {
    const tab = event.target.closest?.('[data-kotbo-metrics] [role="radio"]');
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    if (!tab || !step) return;
    event.preventDefault();
    const tabs = [...tab.parentElement.querySelectorAll('[role="radio"]')];
    selectMetric(tabs[(tabs.indexOf(tab) + step + tabs.length) % tabs.length], true);
  });

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', () => window.kotboAnalytics());
  else window.kotboAnalytics();
})();
