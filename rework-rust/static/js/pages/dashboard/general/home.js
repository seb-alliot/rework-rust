// The home page of a server: how the member lays its blocks out, the layouts they
// keep, and the one a link shares (`?importPreset={token}`).
// The server draws the blocks, `?layout=channels-1-2` answering some of them alone:
// what a block lists depends on its size. Its moves are made here.
// What is saved goes with the forms of the page, whose answers say how it went
// (`general/home/writes.rs`).
import { notices } from 'kotbo/notices';
import { every, onPage } from 'kotbo/page';
import { applyComputedStyles } from 'kotbo/styles';
import { writeDates } from 'kotbo/dates';

onPage('[data-home]', (home, signal) => {
  const grid = home.querySelector('[data-blocks]');
  const { usual, says } = home.dataset;
  const TEXTS = JSON.parse(says);
  const layoutForm = document.getElementById('home-layout');
  const usualLayout = JSON.parse(usual);
  const LARGEST_SPAN = 3;
  /** What a handle is dragged for one more column, or one more row. */
  const DRAGGED = { colSpan: 280, rowSpan: 200 };
  const isPhone = matchMedia('(max-width: 767px)');

  let layout = JSON.parse(home.dataset.layout);
  /** What « Annuler » goes back to: the layout, and its blocks. */
  let before;

  const blocks = () => [...grid.querySelectorAll('[data-block]')];
  const blockOf = (id) => blocks().find((block) => block.dataset.block === id);
  const itemOf = (id) => layout.find((item) => item.id === id);
  const visible = () => layout.filter((item) => item.visible);

  /** Whether what `form` sends goes through. */
  const sent = (form) => new Promise((settle) => {
    form.addEventListener('htmx:afterRequest', ({ detail }) => settle(Boolean(detail.successful)), { once: true });
    form.requestSubmit();
  });

  /** `items` as the layout of the member, or the usual one again. */
  function saves(items) {
    layoutForm.elements.layout.value = items ? JSON.stringify(items) : '';
    return sent(layoutForm);
  }

  /** Every block has its place in it, those it doesn't name hidden at the end. */
  function completed(items) {
    const known = new Map(usualLayout.map((item) => [item.id, item]));
    const kept = [];
    for (const { id, colSpan, rowSpan, visible: isShown } of items) {
      if (known.delete(id)) kept.push({ id, colSpan: spanOf(colSpan), rowSpan: spanOf(rowSpan), visible: Boolean(isShown) });
    }
    return [...kept, ...[...known.values()].map((item) => ({ ...item, colSpan: 1, rowSpan: 1, visible: false }))];
  }

  const spanOf = (span) => Math.min(LARGEST_SPAN, Math.max(1, Math.trunc(span) || 1));

  const isDrawnAs = (block, { colSpan, rowSpan }) =>
    block?.dataset.cols === String(colSpan) && block.dataset.rows === String(rowSpan);

  let latest = 0;
  /** Puts the blocks of the layout in their order, and asks for those that miss or
      that changed size. */
  async function draw() {
    const turn = ++latest;
    arrange();
    const missing = visible().filter((item) => !isDrawnAs(blockOf(item.id), item) || blockOf(item.id).dataset.resized !== undefined);
    if (!missing.length) return;
    const asked = missing.map(({ id, colSpan, rowSpan }) => `${id}-${colSpan}-${rowSpan}`).join(',');
    const address = new URL(location.href);
    address.searchParams.set('layout', asked);
    address.searchParams.delete('importPreset');
    address.searchParams.delete('all');
    const response = await fetch(address);
    if (!response.ok) throw new Error(`blocks of the home page: ${response.status}`);
    const drawn = document.createElement('template');
    drawn.innerHTML = await response.text();
    // Another change was made meanwhile: it asks for what it needs itself.
    if (turn !== latest) return;
    for (const block of [...drawn.content.querySelectorAll('[data-block]')]) {
      applyComputedStyles(block);
      writeDates(block);
      const old = blockOf(block.dataset.block);
      if (old) old.replaceWith(block);
      else grid.append(block);
      block.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
    }
    fillNotes();
    tick();
    arrange();
  }

  const drawOrSay = () => draw().catch(() => notices.error(document.body.dataset.saveFailed));

  function arrange() {
    const shown = visible();
    for (const block of blocks()) if (!shown.some((item) => item.id === block.dataset.block)) block.remove();
    // Moved only when they must be: what is focused stays so.
    shown.map((item) => blockOf(item.id)).filter(Boolean).forEach((block, at) => {
      if (grid.children[at] !== block) grid.insertBefore(block, grid.children[at] ?? null);
    });
    home.querySelector('[data-no-block]').hidden = shown.length > 0 || Boolean(before);
    if (before) blocks().forEach(equip);
    for (const choice of document.querySelectorAll('[data-module]')) {
      const isShown = shown.some((item) => item.id === choice.dataset.module);
      choice.querySelector('[data-is-shown]').hidden = !isShown;
      choice.querySelector('[data-adds]').hidden = isShown;
    }
  }

  /* Laying it out. */

  /** The buttons and the handles of a block. */
  function equip(block, at, all) {
    if (!block.querySelector('[data-block-tools]')) {
      block.append(home.querySelector('template[data-tools]').content.cloneNode(true));
      block.querySelector('.home-block__body').inert = true;
    }
    block.draggable = !isPhone.matches;
    block.querySelector('[data-moves="-1"]').disabled = at === 0;
    block.querySelector('[data-moves="1"]').disabled = at === all.length - 1;
    const item = itemOf(block.dataset.block);
    for (const button of block.querySelectorAll('[data-widens]')) {
      const span = item[button.dataset.widens];
      const said = button.dataset.label.replace('{n}', span);
      button.textContent = `${span}${button.dataset.widens === 'colSpan' ? 'c' : 'r'}`;
      button.title = said;
      button.setAttribute('aria-label', said);
    }
  }

  function showEditing(isEditing) {
    home.classList.toggle('home--editing', isEditing);
    for (const part of home.querySelectorAll('[data-while-editing]')) part.hidden = !isEditing;
    for (const part of home.querySelectorAll('[data-while-reading]')) part.hidden = isEditing;
  }

  function start() {
    before = { layout: structuredClone(layout), blocks: blocks().map((block) => block.cloneNode(true)) };
    showEditing(true);
    arrange();
  }

  function stop() {
    before = undefined;
    for (const tool of grid.querySelectorAll('[data-block-tools]')) tool.remove();
    for (const block of blocks()) {
      block.draggable = false;
      block.querySelector('.home-block__body').inert = false;
    }
    showEditing(false);
    arrange();
  }

  function cancel() {
    latest += 1;
    layout = before.layout;
    grid.replaceChildren(...before.blocks);
    // Copies: htmx doesn't know them yet.
    for (const block of before.blocks) window.htmx.process(block);
    fillNotes();
    stop();
  }

  async function save() {
    if (await saves(layout)) stop();
  }

  async function reset() {
    if (!await saves(null)) return;
    document.getElementById('home-reset').close();
    layout = structuredClone(usualLayout);
    if (before) stop();
    drawOrSay();
  }

  /** With the block before or after it on screen: hidden ones may be between. */
  function move(id, step) {
    const shown = visible();
    const next = shown[shown.findIndex((item) => item.id === id) + step];
    if (!next) return;
    const [from, to] = [layout.indexOf(itemOf(id)), layout.indexOf(next)];
    [layout[from], layout[to]] = [layout[to], layout[from]];
    arrange();
  }

  function resize(id, side, span) {
    itemOf(id)[side] = span;
    const block = blockOf(id);
    block.dataset[side === 'colSpan' ? 'cols' : 'rows'] = span;
    // Shown at its new size at once, its content follows.
    block.dataset.resized = '';
    arrange();
  }

  function add(id) {
    Object.assign(itemOf(id), { visible: true });
    document.getElementById('home-library').close();
    drawOrSay();
    notices.success(TEXTS.home_module_added);
  }

  /** Shows a layout without saving it. */
  function lay(items) {
    layout = completed(items);
    return drawOrSay();
  }

  let dragged;
  grid.addEventListener('dragstart', (event) => {
    const block = event.target.closest?.('[data-block]');
    if (!before || !block) return;
    dragged = block;
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('text/plain', block.dataset.block);
    requestAnimationFrame(() => block.classList.add('home-block--dragged'));
  });
  const markTarget = (target) => {
    for (const block of blocks()) block.classList.toggle('home-block--target', block === target);
  };
  grid.addEventListener('dragover', (event) => {
    if (!dragged) return;
    event.preventDefault();
    const over = event.target.closest('[data-block]');
    markTarget(over === dragged ? null : over);
  });
  grid.addEventListener('dragleave', (event) => {
    if (!grid.contains(event.relatedTarget)) markTarget(null);
  });
  grid.addEventListener('drop', (event) => {
    if (!dragged) return;
    event.preventDefault();
    const over = event.target.closest('[data-block]');
    if (!over || over === dragged) return;
    const [from, to] = [dragged, over].map((block) => layout.indexOf(itemOf(block.dataset.block)));
    layout.splice(to, 0, ...layout.splice(from, 1));
    arrange();
  });
  grid.addEventListener('dragend', () => {
    dragged?.classList.remove('home-block--dragged');
    dragged = undefined;
    markTarget(null);
  });

  grid.addEventListener('pointerdown', (event) => {
    const handle = event.target.closest('[data-stretches]');
    if (!handle) return;
    // Not the start of a drag of the block.
    event.preventDefault();
    const side = handle.dataset.stretches;
    const block = handle.closest('[data-block]');
    const id = block.dataset.block;
    const from = side === 'colSpan' ? event.clientX : event.clientY;
    const span = itemOf(id)[side];
    block.draggable = false;
    handle.setPointerCapture(event.pointerId);
    const stretch = (moved) => {
      const by = (side === 'colSpan' ? moved.clientX : moved.clientY) - from;
      const next = spanOf(Math.max(1, span + Math.round(by / DRAGGED[side])));
      if (next !== itemOf(id)[side]) resize(id, side, next);
    };
    const release = () => {
      handle.removeEventListener('pointermove', stretch);
      arrange();
      if (itemOf(id)[side] !== span) drawOrSay();
    };
    handle.addEventListener('pointermove', stretch);
    handle.addEventListener('lostpointercapture', release, { once: true });
  });

  /* The layouts the member keeps. */

  const kept = () => document.getElementById('home-kept');

  function download(name, content) {
    const url = URL.createObjectURL(new Blob([JSON.stringify(content, null, 2)], { type: 'application/json' }));
    Object.assign(document.createElement('a'), { href: url, download: name }).click();
    URL.revokeObjectURL(url);
  }

  /** Once the server did what the button of a kept layout asks. */
  const PRESET_ACTIONS = {
    async apply(id, items) {
      await lay(items);
      // It is saved already: « Annuler » comes back to it.
      if (before) before = { layout: structuredClone(layout), blocks: blocks().map(bare) };
      document.getElementById('home-presets').close();
    },
    /** Opened by anyone on their own server: `/` leads each to theirs. */
    async share(id) {
      const { shareToken } = kept().querySelector(`[data-id="${CSS.escape(id)}"]`).dataset;
      try {
        await navigator.clipboard.writeText(`${location.origin}/?importPreset=${shareToken}`);
        notices.success(TEXTS.home_link_copied);
      } catch {
        notices.error(TEXTS.home_share_error);
      }
    },
  };
  /** The button that sent the form of the kept layouts, with its layout. */
  let pressed;
  document.getElementById('home-presets-change').addEventListener('htmx:afterRequest', ({ detail }) => {
    if (detail.successful) PRESET_ACTIONS[pressed?.does]?.(pressed.id, pressed.items);
  });

  function exports({ name, description, layout: items }) {
    download(`preset-${name.replace(/\s+/g, '-').toLowerCase()}.json`, { name, description, layout: JSON.parse(items) });
    notices.success(TEXTS.home_preset_exported);
  }

  /** A block as it was before it was equipped. */
  function bare(block) {
    const copy = block.cloneNode(true);
    for (const tool of copy.querySelectorAll('[data-block-tools]')) tool.remove();
    return copy;
  }

  /** Fills in what `form` keeps, or says why there is nothing to send. */
  function fillKept(form) {
    if (!form.elements.name.value.trim()) {
      notices.error(TEXTS.home_name_required);
      return false;
    }
    form.elements.layout.value = JSON.stringify(visible());
    return true;
  }

  /** The same from the JSON pasted in it. */
  function fillImported(form) {
    const written = form.querySelector('[data-written]').value.trim();
    if (!written) return false;
    let read;
    try {
      read = JSON.parse(written);
    } catch {
      notices.error(TEXTS.home_json_import_error);
      return false;
    }
    if (!read?.name || !Array.isArray(read.layout)) {
      notices.error(TEXTS.home_invalid_format);
      return false;
    }
    form.elements.name.value = read.name;
    form.elements.description.value = read.description || TEXTS.home_imported_label;
    form.elements.layout.value = JSON.stringify(read.layout);
    return true;
  }

  /** Keeps the layout of a link among the member's own, and shows it: it is theirs once
      they save it. */
  async function importShared(form) {
    // Said to nobody when it fails: the page is there all the same.
    for (const type of ['htmx:responseError', 'htmx:sendError']) form.addEventListener(type, (event) => event.stopPropagation());
    if (await sent(form)) {
      const items = JSON.parse(kept().querySelector('[data-layout]')?.dataset.layout ?? 'null');
      if (Array.isArray(items)) await lay(items);
    } else console.warn('Failed to import preset from URL');
  }

  const ACTIONS = {
    'starts-layout': start,
    'starts-layout-empty': () => {
      start();
      document.getElementById('home-library').showModal();
    },
    'cancels-layout': cancel,
    'saves-layout': save,
    'resets-layout': reset,
    'exports-layout': () => {
      download('layout-courant.json', { name: TEXTS.home_my_layout, description: TEXTS.home_current_export, layout: visible() });
      notices.success(TEXTS.home_layout_exported);
    },
  };

  document.addEventListener('click', ({ target }) => {
    const button = target.closest('button');
    if (!button) return;
    const { does, moves, widens, hides, adds, laysOut, name, opens, presetDoes } = button.dataset;
    const id = button.closest('[data-block]')?.dataset.block;
    if (does) ACTIONS[does]?.();
    else if (moves) move(id, Number(moves));
    else if (widens) {
      resize(id, widens, (itemOf(id)[widens] % LARGEST_SPAN) + 1);
      drawOrSay();
    } else if (hides !== undefined) {
      itemOf(id).visible = false;
      arrange();
    } else if (adds) add(adds);
    else if (laysOut) {
      lay(JSON.parse(laysOut));
      document.getElementById('home-presets').close();
      notices.success(TEXTS.home_template_applied.replace('{name}', () => name));
    } else if (opens === 'home-presets') window.htmx.trigger(kept(), 'kotbo:opened');
    else if (presetDoes) {
      const row = button.closest('[data-id]').dataset;
      if (presetDoes === 'export') exports(row);
      else pressed = { does: presetDoes, id: row.id, items: JSON.parse(row.layout) };
    }
  }, { signal });

  // Not read: the list says there is nothing.
  for (const type of ['htmx:responseError', 'htmx:sendError']) {
    document.getElementById('home-presets').addEventListener(type, (event) => {
      if (event.target !== kept()) return;
      event.stopPropagation();
      const none = kept().querySelector('[data-no-layout]');
      if (none) none.hidden = false;
    });
  }

  // Before htmx hears of it: it sends what is filled in here.
  document.addEventListener('submit', (event) => {
    const { keepsLayout, importsLayout } = event.target.dataset;
    if (keepsLayout === undefined && importsLayout === undefined) return;
    if (keepsLayout !== undefined ? fillKept(event.target) : fillImported(event.target)) return;
    event.preventDefault();
    event.stopPropagation();
  }, { capture: true, signal });
  for (const form of document.querySelectorAll('[data-keeps-layout], [data-imports-layout]')) {
    form.addEventListener('htmx:afterRequest', ({ detail }) => { if (detail.successful) form.reset(); });
  }

  /* What the blocks do by themselves. */

  const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
  const CLOCK = {
    time: (now) => now.toLocaleTimeString(LANGUAGE),
    date: (now) => now.toLocaleDateString(LANGUAGE, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }),
  };

  function tick() {
    const now = new Date();
    for (const part of grid.querySelectorAll('[data-clock]')) part.textContent = CLOCK[part.dataset.clock](now);
  }

  /** The notes stay on this device. */
  function fillNotes() {
    for (const notes of grid.querySelectorAll('[data-kept-as]')) notes.value = localStorage.getItem(notes.dataset.keptAs) ?? '';
  }
  grid.addEventListener('input', ({ target }) => {
    if (target.dataset.keptAs) localStorage.setItem(target.dataset.keptAs, target.value);
  });

  fillNotes();
  tick();
  every(1000, tick, signal);

  const forget = () => {
    if (new URLSearchParams(location.search).has('importPreset')) history.replaceState(history.state, '', location.pathname);
  };
  const shared = document.getElementById('home-shared');
  const bringShared = () => importShared(shared).finally(forget);
  if (!shared) forget();
  else if (document.readyState === 'complete') bringShared();
  // Not sooner: htmx reads the forms of the page once it is there.
  else addEventListener('load', bringShared, { once: true, signal });
});
