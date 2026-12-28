// What is checked of the plan of a server, and what goes together in it: a category and its
// channels, an element and what it depends on.
const MEMBER_ROLE = 'role.member';
const CAPTCHA = 'captcha';

/** `draw` is called after each change. */
export function picksOf(draw) {
  let plan = [];
  let selection = new Set();

  const inSection = (section) => plan.filter((item) => item.section === section);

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

  return {
    CAPTCHA,
    toggle,
    toggleAll,
    toggleCategory,
    verifyBy,
    hasCaptcha,
    /** The plan as the server knows it. */
    follow(next) { plan = next; },
    has: (key) => selection.has(key),
    count: () => selection.size,
    keys: () => [...selection],
    picked: () => plan.filter(({ key }) => selection.has(key)),
    keysIn: (section) => inSection(section).map(({ key }) => key),
    hasMembers: () => selection.has(MEMBER_ROLE),
    pickAll: () => pick(new Set(plan.filter(({ section }) => section !== CAPTCHA || hasCaptcha()).map(({ key }) => key))),
    pickNone() {
      selection = new Set();
      draw();
    },
    /** What is advised: `keys`. */
    pickThese: (keys, options) => pick(new Set(keys), options),
  };
}
