// The panel of `/setup` that lays the server out at once. The server draws it with
// everything it may hold (`?part=structure`); what is checked is kept here, and what
// is shown follows it.
import { confirms, notices } from 'kotbo/notices';
import { writeDates } from 'kotbo/dates';
import { show } from 'kotbo/live-parts';
import { onPage } from 'kotbo/page';
import { read } from 'kotbo/read';

const MEMBER_ROLE = 'role.member';
const LOG_CHANNEL = 'staff.log';
const CAPTCHA = 'captcha';
/** What the member has to read and may follow. */
const LONG_NOTICE = 12_000;

onPage('[data-structure]', (card, signal) => {
  const asked = card.querySelector('[data-asked]');
  const fold = card.querySelector('[data-does="folds-structure"]');

  let panel;
  let plan = [];
  let texts = {};
  let selection = new Set();
  /** What the member says is already there: an element of the plan to its Discord id. */
  let existing = {};
  let isBusy = false;

  const dataOf = (name) => JSON.parse(panel.dataset[name]);
  const fieldsOf = (kind) => panel.querySelectorAll(`[name="structure-${kind}"]`);
  const inSection = (section) => plan.filter((item) => item.section === section);
  const isApplied = () => panel.dataset.applied !== undefined;
  const isLocked = () => isApplied() || isBusy;
  const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole);

  /* What goes together. */

  /** A category is there for its channels alone. */
  function withCategories(next) {
    for (const category of plan.filter(({ kind }) => kind === 'category')) {
      const isUsed = plan.some(({ parent, section, key }) => parent === category.key && section === category.section && next.has(key));
      if (isUsed) next.add(category.key);
      else next.delete(category.key);
    }
    return next;
  }

  /** What a section can't do without follows it. */
  function withRequired(next) {
    for (const item of plan) {
      if (!item.required || item.section === 'modules') continue;
      if (inSection(item.section).some(({ key }) => next.has(key))) next.add(item.key);
      else next.delete(item.key);
    }
    return next;
  }

  /** Checking brings what the element depends on, unchecking takes what depends on it
      along. Again until nothing moves: a dependency may have its own. */
  function withDependencies(next, isRemoving) {
    for (let pass = 0; pass < plan.length; pass += 1) {
      let hasMoved = false;
      for (const { key, dependsOn } of plan) {
        if (!dependsOn || !next.has(key) || next.has(dependsOn)) continue;
        if (isRemoving) next.delete(key);
        else next.add(dependsOn);
        hasMoved = true;
      }
      if (!hasMoved) break;
    }
    return next;
  }

  /** A channel that was just checked turns its module on; unchecked by hand, the module
      stays so. */
  function withModules(before, next) {
    for (const { key, kind, linkedTo } of plan) {
      if (kind === 'module' && linkedTo && next.has(linkedTo) && !before.has(linkedTo)) next.add(key);
    }
    return next;
  }

  function pick(next, { linksModules = true, isRemoving = false } = {}) {
    const settled = withCategories(withDependencies(withRequired(next), isRemoving));
    selection = linksModules ? withModules(selection, settled) : settled;
    draw();
  }

  /** Checks all of them, or unchecks them when they all are. */
  function toggleAll(keys, tested = keys) {
    const next = new Set(selection);
    const isRemoving = tested.every((key) => next.has(key));
    for (const key of keys) {
      if (isRemoving) next.delete(key);
      else next.add(key);
    }
    pick(next, { isRemoving });
  }

  function toggle(key) {
    const item = plan.find((one) => one.key === key);
    const next = new Set(selection);
    const isRemoving = next.has(key);
    // Without what it can't do without, the whole section goes.
    if (isRemoving && item.required) for (const one of inSection(item.section)) next.delete(one.key);
    else if (isRemoving) next.delete(key);
    else next.add(key);
    pick(next, { isRemoving });
  }

  function toggleCategory(category) {
    const channels = plan.filter(({ parent }) => parent === category).map(({ key }) => key);
    toggleAll([...channels, category], channels);
  }

  /** Both ways need the role of the members: there is nothing to give without it. */
  function verifyBy(way) {
    const next = new Set(selection).add(MEMBER_ROLE);
    for (const { key } of inSection(CAPTCHA)) {
      if (way === CAPTCHA) next.add(key);
      else next.delete(key);
    }
    pick(next);
  }

  const hasCaptcha = () => inSection(CAPTCHA).some(({ key }) => selection.has(key));

  const ACTIONS = {
    'picks-all': () => pick(new Set(plan.filter(({ section }) => section !== CAPTCHA || hasCaptcha()).map(({ key }) => key))),
    'picks-none': () => {
      selection = new Set();
      draw();
    },
    'picks-usual': () => pick(new Set(dataOf('usual'))),
    'picks-full': () => pick(new Set(dataOf('full'))),
    'lays-out': layOut,
    'speaks-as-discord': () => speak(''),
    'folds-structure': () => openPanel(fold.getAttribute('aria-expanded') !== 'true'),
  };

  /* What is shown. */

  function drawBox(box, keys) {
    const checked = keys.filter((key) => selection.has(key)).length;
    box.checked = keys.length > 0 && checked === keys.length;
    box.indeterminate = checked > 0 && !box.checked;
  }

  /** What the server has for each element, but what another one took already. */
  function drawExisting() {
    for (const row of panel.querySelectorAll('[data-existing-for]')) {
      const key = row.dataset.existingFor;
      const select = row.querySelector('select');
      const taken = new Set(Object.entries(existing).filter(([other]) => other !== key).map(([, id]) => id));
      const [, ...options] = select.options;
      for (const option of options) option.disabled = taken.has(option.value);
      const value = options.find((option) => option.value === existing[key])?.value ?? '';
      if (select.value !== value) {
        select.value = value;
        // For `search_select.js` alone: it doesn't bubble.
        select.dispatchEvent(new Event('change'));
      }
      row.hidden = isLocked() || !selection.has(key) || options.every(({ disabled }) => disabled);
    }
    const matches = dataOf('matches');
    for (const hint of panel.querySelectorAll('[data-detected]')) {
      const key = hint.dataset.detected;
      hint.hidden = !existing[key] || matches[key]?.id !== existing[key];
    }
  }

  function draw() {
    for (const box of fieldsOf('element')) box.checked = selection.has(box.value);
    for (const box of fieldsOf('section')) drawBox(box, inSection(box.value).map(({ key }) => key));
    for (const box of fieldsOf('category')) box.checked = selection.has(box.value);
    const hasMembers = selection.has(MEMBER_ROLE);
    panel.classList.toggle('structure--open', !hasMembers);
    for (const way of fieldsOf('verification')) way.checked = hasMembers && (way.value === CAPTCHA) === hasCaptcha();
    for (const part of panel.querySelectorAll('[data-with-captcha]')) part.hidden = !hasCaptcha();
    for (const part of panel.querySelectorAll('[data-shown-with]')) part.hidden = !selection.has(part.dataset.shownWith);
    for (const group of panel.querySelectorAll('[data-group]')) group.hidden = !group.querySelector('li:not([hidden])');
    for (const part of panel.querySelectorAll('[data-muted]')) part.hidden = !selection.has(part.dataset.muted) || selection.has(LOG_CHANNEL);
    panel.querySelector('[data-nothing]').hidden = selection.size > 0;
    const picked = plan.filter(({ key }) => selection.has(key));
    const counts = {
      channels: picked.filter(({ kind }) => ['category', 'text', 'voice'].includes(kind)).length,
      roles: picked.filter(({ kind }) => kind === 'role').length,
      modules: picked.filter(({ kind }) => kind === 'module').length,
    };
    for (const part of panel.querySelectorAll('[data-counts]')) {
      const count = counts[part.dataset.counts];
      part.textContent = filled(part.dataset.text, { count });
      part.hidden = part.dataset.counts === 'modules' && !count;
    }
    panel.querySelector('[data-options]').disabled = isLocked();
    const button = panel.querySelector('[data-does="lays-out"]');
    button.disabled = panel.dataset.canApply === undefined || !selection.size || isBusy;
    const takeover = panel.querySelector('[data-does="picks-full"]');
    if (takeover) takeover.disabled = isLocked();
    drawExisting();
  }

  function openPanel(isOpen) {
    const { hide, review, open } = fold.dataset;
    const folded = card.querySelector('[data-folded]');
    const isDone = Boolean(panel) && isApplied();
    document.getElementById('structure-panel').hidden = !isOpen;
    fold.setAttribute('aria-expanded', String(isOpen));
    fold.textContent = isOpen ? hide : isDone ? review : open;
    folded.hidden = isOpen;
    if (isDone) folded.textContent = folded.dataset.done;
  }

  /** `keepsPicks`: after a setup that stopped, or when only the names change. */
  async function load({ keepsPicks = false } = {}) {
    const address = new URL(location.pathname, location.origin);
    address.searchParams.set('part', 'structure');
    asked.setAttribute('aria-busy', 'true');
    if (signal.aborted) return;
    try {
      asked.replaceChildren(await read(address, { as: 'part' }));
    } catch {
      asked.textContent = asked.dataset.failed;
    }
    asked.removeAttribute('aria-busy');
    panel = asked.querySelector('[data-panel]');
    if (!panel) return;
    writeDates(panel);
    // Its lists of channels and roles are filled, then dressed.
    panel.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
    plan = dataOf('plan');
    texts = dataOf('says');
    if (keepsPicks) return draw();
    // What was recognized is only a suggestion: it shows, and can be changed.
    existing = Object.fromEntries(Object.entries(dataOf('matches')).map(([key, { id }]) => [key, id]));
    pick(new Set(dataOf('selection')), { linksModules: false });
  }

  /* What is written. */

  const namesOf = (items, isCreated) => items.filter(({ created }) => created === isCreated).map(({ name }) => name).join(', ') || '-';
  const warn = (warnings) => {
    for (const warning of warnings ?? []) notices.error(`${texts.st_warnings_title} · ${warning}`);
  };

  /** What the bot answers to the form `id`, filled with `values`. Its refusal too: a setup
      that stopped says in it what it had made. */
  function ask(id, values) {
    const form = document.getElementById(id);
    for (const [name, value] of Object.entries(values)) form.elements[name].value = value;
    return new Promise((settle) => {
      form.addEventListener('htmx:afterRequest', ({ detail: { successful, xhr } }) => {
        let answer;
        try {
          answer = JSON.parse(xhr.responseText);
        } catch {
          answer = {};
        }
        settle({ ...answer, isDone: Boolean(successful) });
      }, { once: true });
      form.requestSubmit();
    });
  }
  // Said here, with the rest of the answer.
  for (const type of ['htmx:responseError', 'htmx:sendError']) {
    for (const id of ['setup-language', 'setup-apply']) document.getElementById(id).addEventListener(type, (event) => event.stopPropagation());
  }

  function tellDone({ items, modules, preparedModules, panelSent, warnings }, moduleNames) {
    notices.success(texts.st_success);
    notices.success(filled(texts.st_success_detail, { created: namesOf(items, true), reused: namesOf(items, false) }));
    const named = (ids) => ids.map((id) => moduleNames[id] ?? id).join(', ');
    if (modules?.length) notices.success(filled(texts.st_success_modules, { modules: named(modules) }));
    // Set, but waiting for a plan: nothing failed, nothing is to do again.
    if (preparedModules?.length) {
      notices.info(filled(texts.st_prepared_modules_info, { count: preparedModules.length, names: named(preparedModules) }), {
        time: LONG_NOTICE,
        link: { href: asked.dataset.offers, textContent: texts.st_prepared_modules_cta },
      });
    }
    if (panelSent) notices.success(texts.st_panel_sent);
    warn(warnings);
  }

  async function layOut() {
    const modules = plan.filter(({ key, kind }) => kind === 'module' && selection.has(key));
    const { confirms: title, confirmsLabel, confirmsCount, confirmsModules } = panel.dataset;
    const moduleNames = dataOf('moduleNames');
    const question = [filled(confirmsCount, { count: selection.size - modules.length })];
    if (modules.length) question.push(filled(confirmsModules, { modules: modules.map(({ moduleId, name }) => moduleNames[moduleId] ?? name).join(', ') }));
    if (!await confirms({ title, description: question.join(' '), confirmLabel: confirmsLabel })) return;

    isBusy = true;
    draw();
    const label = panel.querySelector('[data-does="lays-out"] [data-label]');
    const usualLabel = label.textContent;
    label.textContent = label.parentElement.dataset.busyLabel;
    const answer = await ask('setup-apply', { selection: JSON.stringify([...selection]), adopt: JSON.stringify(existing) });
    isBusy = false;
    label.textContent = usualLabel;
    if (answer.isDone && answer.success) {
      tellDone(answer, moduleNames);
      await load();
      // Some of the steps are done by it.
      if (!signal.aborted) show(location.href, { isAsked: false });
    } else {
      notices.error(answer.error ?? texts.st_err_apply);
      const items = answer.items ?? [];
      if (items.length) notices.error(filled(texts.st_partial_detail, { created: namesOf(items, true), reused: namesOf(items, false) }));
      warn(answer.warnings);
      // Laid out meanwhile from elsewhere, it can't be again.
      if (items.length || answer.appliedAt) await load({ keepsPicks: !answer.appliedAt });
      else draw();
    }
  }

  /** The names of the plan come in the language of the server. Empty: that of Discord. */
  async function speak(language) {
    for (const field of panel.querySelectorAll('.plan-language :is(fieldset, button)')) field.disabled = true;
    const { isDone, rerender, error } = await ask('setup-language', { language });
    if (!isDone) notices.error(typeof error === 'string' ? error : document.body.dataset.saveFailed);
    else if (rerender?.failed) notices.error(filled(texts.home_botlanguage_panels_failed, { n: rerender.failed }));
    else if (rerender?.updated) notices.success(filled(texts.home_botlanguage_panels_updated, { n: rerender.updated }));
    await load({ keepsPicks: true });
  }

  card.addEventListener('click', ({ target }) => ACTIONS[target.closest('button[data-does]')?.dataset.does]?.());
  const CHANGES = {
    'structure-element': toggle,
    'structure-section': (section) => toggleAll(inSection(section).map(({ key }) => key)),
    'structure-category': toggleCategory,
    'structure-verification': verifyBy,
    'structure-language': speak,
  };
  card.addEventListener('change', ({ target }) => {
    const { existingFor: key } = target.closest('[data-existing-for]')?.dataset ?? {};
    if (!key) return CHANGES[target.name]?.(target.value);
    if (target.value) existing[key] = target.value;
    else delete existing[key];
    drawExisting();
  });

  // Once laid out, it is only there to be seen again.
  load().then(() => {
    if (panel && !signal.aborted) openPanel(!isApplied());
  });
});
