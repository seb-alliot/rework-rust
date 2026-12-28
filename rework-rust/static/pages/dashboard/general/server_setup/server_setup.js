// The panel of `/setup` that lays the server out at once. The server draws it with
// everything it may hold (`?part=structure`); what is checked is kept here, and what
// is shown follows it.
import { confirms } from 'kotbo/notices';
import { writeDates } from 'kotbo/dates';
import { show } from 'kotbo/live-parts';
import { onPage } from 'kotbo/page';
import { read } from 'kotbo/read';
import { ask, filled, tellDone, tellLanguage, tellRefused } from './answers.js';
import { picksOf } from './picks.js';

const LOG_CHANNEL = 'staff.log';

onPage('[data-structure]', (card, signal) => {
  const asked = card.querySelector('[data-asked]');
  const fold = card.querySelector('[data-does="folds-structure"]');

  let panel;
  let texts = {};
  const picks = picksOf(draw);
  /** What the member says is already there: an element of the plan to its Discord id. */
  let existing = {};
  let isBusy = false;

  const dataOf = (name) => JSON.parse(panel.dataset[name]);
  const fieldsOf = (kind) => panel.querySelectorAll(`[name="structure-${kind}"]`);
  const isApplied = () => panel.dataset.applied !== undefined;
  const isLocked = () => isApplied() || isBusy;

  const ACTIONS = {
    'picks-all': picks.pickAll,
    'picks-none': picks.pickNone,
    'picks-usual': () => picks.pickThese(dataOf('usual')),
    'picks-full': () => picks.pickThese(dataOf('full')),
    'lays-out': layOut,
    'speaks-as-discord': () => speak(''),
    'folds-structure': () => openPanel(fold.getAttribute('aria-expanded') !== 'true'),
  };

  /* What is shown. */

  function drawBox(box, keys) {
    const checked = keys.filter((key) => picks.has(key)).length;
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
      row.hidden = isLocked() || !picks.has(key) || options.every(({ disabled }) => disabled);
    }
    const matches = dataOf('matches');
    for (const hint of panel.querySelectorAll('[data-detected]')) {
      const key = hint.dataset.detected;
      hint.hidden = !existing[key] || matches[key]?.id !== existing[key];
    }
  }

  function draw() {
    for (const box of fieldsOf('element')) box.checked = picks.has(box.value);
    for (const box of fieldsOf('section')) drawBox(box, picks.keysIn(box.value));
    for (const box of fieldsOf('category')) box.checked = picks.has(box.value);
    const hasMembers = picks.hasMembers();
    panel.classList.toggle('structure--open', !hasMembers);
    for (const way of fieldsOf('verification')) way.checked = hasMembers && (way.value === picks.CAPTCHA) === picks.hasCaptcha();
    for (const part of panel.querySelectorAll('[data-with-captcha]')) part.hidden = !picks.hasCaptcha();
    for (const part of panel.querySelectorAll('[data-shown-with]')) part.hidden = !picks.has(part.dataset.shownWith);
    for (const group of panel.querySelectorAll('[data-group]')) group.hidden = !group.querySelector('li:not([hidden])');
    for (const part of panel.querySelectorAll('[data-muted]')) part.hidden = !picks.has(part.dataset.muted) || picks.has(LOG_CHANNEL);
    panel.querySelector('[data-nothing]').hidden = picks.count() > 0;
    const picked = picks.picked();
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
    button.disabled = panel.dataset.canApply === undefined || !picks.count() || isBusy;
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
    picks.follow(dataOf('plan'));
    texts = dataOf('says');
    if (keepsPicks) return draw();
    // What was recognized is only a suggestion: it shows, and can be changed.
    existing = Object.fromEntries(Object.entries(dataOf('matches')).map(([key, { id }]) => [key, id]));
    picks.pickThese(dataOf('selection'), { linksModules: false });
  }

  /* What is written. */

  // Said here, with the rest of the answer.
  for (const type of ['htmx:responseError', 'htmx:sendError']) {
    for (const id of ['setup-language', 'setup-apply']) document.getElementById(id).addEventListener(type, (event) => event.stopPropagation());
  }

  async function layOut() {
    const modules = picks.picked().filter(({ kind }) => kind === 'module');
    const { confirms: title, confirmsLabel, confirmsCount, confirmsModules } = panel.dataset;
    const moduleNames = dataOf('moduleNames');
    const question = [filled(confirmsCount, { count: picks.count() - modules.length })];
    if (modules.length) question.push(filled(confirmsModules, { modules: modules.map(({ moduleId, name }) => moduleNames[moduleId] ?? name).join(', ') }));
    if (!await confirms({ title, description: question.join(' '), confirmLabel: confirmsLabel })) return;

    isBusy = true;
    draw();
    const label = panel.querySelector('[data-does="lays-out"] [data-label]');
    const usualLabel = label.textContent;
    label.textContent = label.parentElement.dataset.busyLabel;
    const answer = await ask('setup-apply', { selection: JSON.stringify(picks.keys()), adopt: JSON.stringify(existing) });
    isBusy = false;
    label.textContent = usualLabel;
    if (answer.isDone && answer.success) {
      tellDone(answer, texts, moduleNames, asked.dataset.offers);
      await load();
      // Some of the steps are done by it.
      if (!signal.aborted) show(location.href, { isAsked: false });
    } else {
      tellRefused(answer, texts);
      // Laid out meanwhile from elsewhere, it can't be again.
      if (answer.items?.length || answer.appliedAt) await load({ keepsPicks: !answer.appliedAt });
      else draw();
    }
  }

  /** The names of the plan come in the language of the server. Empty: that of Discord. */
  async function speak(language) {
    for (const field of panel.querySelectorAll('.plan-language :is(fieldset, button)')) field.disabled = true;
    tellLanguage(await ask('setup-language', { language }), texts);
    await load({ keepsPicks: true });
  }

  card.addEventListener('click', ({ target }) => ACTIONS[target.closest('button[data-does]')?.dataset.does]?.());
  const CHANGES = {
    'structure-element': picks.toggle,
    'structure-section': (section) => picks.toggleAll(picks.keysIn(section)),
    'structure-category': picks.toggleCategory,
    'structure-verification': picks.verifyBy,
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
