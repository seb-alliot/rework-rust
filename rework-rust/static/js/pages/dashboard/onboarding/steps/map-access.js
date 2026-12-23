// Which channel is what. Each element of the server template gets a choice: one the
// server has, a new one, or nothing. All of it is settled at first with what the bot
// recognised, so that the member only corrects.
import { readMarkdown } from 'kotbo/markdown';
import { dormantModules, elementsFor, isSkippable } from 'kotbo/onboarding-mapping';
import { filled, onScreen } from 'kotbo/onboarding-screens';
import { server } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';

const CREATE = 'create';
const SKIP = 'skip';

const isCategory = ({ kind }) => kind === 'category';
const decisionOf = ({ key }) => wizard.mapping[key] ?? { mode: CREATE, id: null };
const valueOf = (element) => {
  const { mode, id } = decisionOf(element);
  return mode === 'adopt' && id ? id : mode;
};
const matchOf = ({ key }) => server.template.matches[key];
/** Kotbo made it: another choice would leave its messages behind. */
const isLocked = (element) => matchOf(element)?.source === 'ref';

onScreen('map-access', (root) => {
  const box = root.querySelector('[data-mapping]');
  const said = JSON.parse(box.dataset.said);
  const part = (name) => box.querySelector(`[data-${name}]`);
  const copyOf = (name) => box.querySelector(`template[data-${name}]`).content.cloneNode(true);
  const sections = [...box.querySelectorAll('[data-sections]')].map((section) => ({ section, keys: section.dataset.sections.split(' '), lines: [] }));

  /** The template the lines were made from. */
  let drawnFrom = null;
  /** `{ element, line, select }` by key. */
  let drawn = new Map();

  /* The lines. */

  /** What the server has of the same kind, with what was recognised past the limit of
   * the inventory. */
  function candidatesFor(element) {
    const { inventory } = server.template;
    const there = element.kind === 'role' ? inventory.roles : inventory.channels.filter(({ kind }) => kind === element.kind);
    const match = matchOf(element);
    return match && there.every(({ id }) => id !== match.id) ? [match, ...there] : there;
  }

  function fillSelect(select, element) {
    const option = (text, value, icon) => {
      const made = new Option(text, value);
      if (icon) made.dataset.icon = icon;
      return made;
    };
    const canSkip = !isCategory(element) && isSkippable(element);
    select.id = `map-${element.key.replaceAll('.', '-')}`;
    select.dataset.key = element.key;
    select.disabled = isLocked(element);
    select.toggleAttribute('data-clearable', canSkip && !isLocked(element));
    select.append(
      option(filled(said.obx_mp_create, { name: element.name }), CREATE, 'plus'),
      ...(canSkip ? [option(said.obx_mp_skip, SKIP, 'x')] : []),
      ...candidatesFor(element).map(({ id, name }) => option(name, id)),
    );
    // A role the bot can't give is never proposed.
    if (element.kind === 'role') {
      for (const { id, assignable } of server.template.inventory.roles) {
        if (!assignable) [...select.options].find(({ value }) => value === id).dataset.outOfReach = '';
      }
    }
  }

  /** The “i” of an element, for those that have one. */
  function tipOf({ key, kind, name }) {
    const model = box.querySelector(`template[data-tip="${key}"]`);
    if (!model) return [];
    const tip = model.content.cloneNode(true);
    tip.querySelector('[data-info-tip]').setAttribute('aria-label', filled(said.onb_info_aria, { name }));
    tip.querySelector('.onboarding-tip__label').append(name);
    tip.querySelector('.discord-message-preview__channel').textContent = kind === 'text' ? name : box.dataset.usualChannel;
    tip.querySelectorAll('[data-markdown]').forEach(readMarkdown);
    return [tip];
  }

  function makeLine(element) {
    const copy = copyOf(isCategory(element) ? 'category' : 'line');
    const line = copy.firstElementChild;
    const select = line.querySelector('select');
    const label = line.querySelector('[data-label]');
    fillSelect(select, element);
    label.htmlFor = select.id;
    if (isCategory(element)) {
      line.querySelector('[data-locked]').hidden = !isLocked(element);
    } else {
      for (const icon of line.querySelectorAll('[data-kind]')) if (icon.dataset.kind !== element.kind) icon.remove();
      label.textContent = element.name;
      label.after(...tipOf(element));
    }
    drawn.set(element.key, { element, line, select });
    return line;
  }

  /** Each category, then what goes in it; what has none comes with the first. */
  function inOrder(elements) {
    const categories = elements.filter(isCategory);
    const others = elements.filter((element) => !isCategory(element));
    if (!categories.length) return others;
    const homeOf = ({ parent }) => categories.find(({ key }) => key === parent) ?? categories[0];
    return categories.flatMap((category) => [category, ...others.filter((element) => homeOf(element) === category)]);
  }

  function makeLines() {
    drawn = new Map();
    const elements = elementsFor(server.template.plan, wizard.theme);
    for (const one of sections) {
      const lines = inOrder(elements.filter(({ section }) => one.keys.includes(section)));
      one.lines = lines.filter((element) => !isCategory(element));
      one.section.hidden = !lines.length;
      // Only what is to be made deserves a look. The member opens and closes them after.
      if (!drawnFrom) one.section.open = one.lines.some((element) => decisionOf(element).mode === CREATE);
      one.section.querySelector('[data-lines]').replaceChildren(...lines.map(makeLine));
    }
    for (const { element, select } of drawn.values()) select.value = valueOf(element);
    // For the search of the choices, and the bubbles.
    box.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
    drawnFrom = server.template;
  }

  /* What they say. */

  function destinationOf({ parent }) {
    const category = drawn.get(parent)?.element;
    const { mode, id } = category ? decisionOf(category) : { mode: SKIP };
    if (mode === SKIP) return said.obx_mp_root;
    if (mode === CREATE) return filled(said.obx_mp_in_new, { name: category.name });
    const chosen = candidatesFor(category).find((channel) => channel.id === id);
    return chosen ? filled(said.obx_mp_in, { name: chosen.name }) : said.obx_mp_in_chosen;
  }

  function noteOf(element) {
    if (isLocked(element)) return said.obx_mp_locked_line;
    const { mode, id } = decisionOf(element);
    if (mode === 'adopt') return matchOf(element)?.id === id ? said.obx_mp_suggested : '';
    // A role isn't in a category.
    return mode === CREATE && element.kind !== 'role' ? filled(said.obx_mp_will_create, { where: destinationOf(element) }) : '';
  }

  /** One can't be two things, the second would undo the first. A category can hold
   * several sections. */
  function drawOffered({ element, select }, takenBy) {
    const current = valueOf(element);
    for (const option of select.options) {
      const holder = isCategory(element) ? undefined : takenBy.get(option.value);
      option.disabled = option.value !== current && (option.dataset.outOfReach !== undefined || (holder !== undefined && holder !== element.key));
    }
    if (select.value === current) return;
    select.value = current;
    // Not bubbling: only the shown text follows.
    select.dispatchEvent(new Event('change'));
  }

  function drawLine({ element, line }) {
    const isSkipped = decisionOf(element).mode === SKIP;
    line.classList.toggle('is-skipped', isSkipped);
    if (isCategory(element)) {
      line.querySelector('[data-empty]').hidden = !isSkipped;
      line.querySelector('[data-select-box]').hidden = isSkipped;
    } else {
      const note = line.querySelector('[data-note]');
      note.textContent = noteOf(element);
      note.hidden = !note.textContent;
      note.classList.toggle('is-locked', isLocked(element));
    }
  }

  function tallyOf(lines) {
    const count = (mode) => lines.filter((element) => decisionOf(element).mode === mode).length;
    return filled(said.onb_map_tally, { adopted: count('adopt'), created: count(CREATE), skipped: count(SKIP) });
  }

  function drawDormant() {
    const modules = dormantModules(server.template.plan, wizard.mapping);
    part('dormant').hidden = !modules.length;
    part('dormant-names').textContent = modules.map(({ name }) => name).join(', ');
    part('dormant-says').textContent = modules.length > 1 ? said.obx_mp_dormant_many : said.obx_mp_dormant_one;
  }

  /* What is chosen. */

  /** The bot adds the category of any channel kept, and only then: it isn't asked. */
  function followChannels({ parent }) {
    const category = drawn.get(parent)?.element;
    if (!category) return;
    const isUsed = [...drawn.values()].some(({ element }) => element.parent === parent && decisionOf(element).mode !== SKIP);
    const isKept = decisionOf(category).mode !== SKIP;
    if (isUsed === isKept) return;
    const match = matchOf(category);
    if (!isUsed) wizard.decide(category.key, { mode: SKIP, id: null });
    else wizard.decide(category.key, match ? { mode: 'adopt', id: match.id } : { mode: CREATE, id: null });
  }

  box.addEventListener('change', ({ target }) => {
    const element = drawn.get(target.dataset.key)?.element;
    if (!element) return;
    // The cross is “nothing” too.
    const value = target.value || SKIP;
    wizard.decide(element.key, value === CREATE || value === SKIP ? { mode: value, id: null } : { mode: 'adopt', id: value });
    followChannels(element);
  });

  return {
    redraw() {
      if (drawnFrom !== server.template) makeLines();
      const takenBy = new Map([...drawn.values()]
        .filter(({ element }) => !isCategory(element) && decisionOf(element).mode === 'adopt')
        .map(({ element }) => [decisionOf(element).id, element.key]));
      for (const line of drawn.values()) {
        drawOffered(line, takenBy);
        drawLine(line);
      }
      for (const { section, lines } of sections) section.querySelector('[data-section-tally]').textContent = tallyOf(lines);
      part('tally').textContent = tallyOf(sections.flatMap(({ lines }) => lines));
      drawDormant();
    },
    actions: { continues: () => wizard.complete('map-access') },
  };
});
