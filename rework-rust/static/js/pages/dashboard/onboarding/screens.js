// The screens of the setup, each asked from the server when its step opens
// (`?screen=<name>`). The script of a step says with `onScreen` what its screen does.
import { applyComputedStyles } from 'kotbo/styles';
import { readMarkdown } from 'kotbo/markdown';
import { notices } from 'kotbo/notices';
import { wizard } from 'kotbo/onboarding-wizard';

/** Past it, the page shows that it is waiting. */
const SOON = 250;

const page = document.querySelector('[data-onboarding]');
const place = document.querySelector('[data-screens]');
const waits = place.querySelector('[data-screen-waits]');
const failure = place.querySelector('[data-screen-failed]');

const scripts = new Map();
/** The parts asked before their step, then those kept for the visit. */
const asked = new Map();

/** The part on the page: `{ name, root, redraw, actions }`. */
let shown = null;
/** The one asked for: another may have been since. */
let expected = null;

/**
 * What the screen `name` does. `setUp(root)` is called each time its part is put on the
 * page, and returns `{ redraw, actions }`, both optional: `redraw()` runs then and at
 * each change of the setup; `actions[name](button)` runs for a `data-does="name"`.
 * `isKept`: the part is asked once a visit, and stays as the member left it.
 */
export function onScreen(name, setUp, { isKept = false } = {}) {
  scripts.set(name, { setUp, isKept });
}

/** `{key}` replaced by its value. */
export const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole);

async function ask(name) {
  const address = new URL(location.pathname, location.origin);
  address.searchParams.set('screen', name);
  const response = await fetch(address);
  // Signed out meanwhile: the page of the sign-in isn't a screen.
  if (response.redirected) return location.reload();
  if (!response.ok) throw new Error(`the screen ${name}: ${response.status}`);
  const root = Object.assign(document.createElement('div'), { className: 'onboarding__part' });
  root.innerHTML = await response.text();
  return { name, root };
}

/** Asks for a slow screen before its step opens. */
export function prepare(name) {
  if (!asked.has(name)) {
    const part = ask(name);
    asked.set(name, part);
    part.catch(() => asked.delete(name));
  }
  return asked.get(name);
}

function putOnPage(part) {
  shown?.root.remove();
  shown = part;
  part.root.inert = false;
  place.append(part.root);
  if (part.isSetUp) return;
  part.isSetUp = true;
  applyComputedStyles(part.root);
  part.root.querySelectorAll('[data-markdown]').forEach(readMarkdown);
  // For the scripts of the components in it.
  part.root.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
  Object.assign(part, scripts.get(part.name)?.setUp(part.root));
}

function redraw() {
  const { root } = shown;
  for (const screen of root.querySelectorAll('[data-steps]')) {
    const isHere = screen.dataset.steps.split(' ').includes(wizard.step);
    // Another question starts at its top.
    if (isHere && screen.hidden) scrollTo(0, 0);
    screen.hidden = !isHere;
  }
  for (const part of root.querySelectorAll('[data-for-kind]')) part.hidden = part.dataset.forKind !== wizard.kind;
  for (const button of root.querySelectorAll('[data-does="goes-back"]')) button.hidden = wizard.isFirst;
  shown.redraw?.();
}

async function open(name) {
  expected = name;
  failure.hidden = true;
  // What is still shown is answered already.
  if (shown) shown.root.inert = true;
  const waiting = setTimeout(() => {
    if (expected !== name) return;
    shown?.root.remove();
    shown = null;
    for (const why of waits.querySelectorAll('[data-waits-for]')) why.hidden = why.dataset.waitsFor !== name;
    waits.hidden = false;
  }, SOON);
  try {
    const part = await prepare(name);
    if (!scripts.get(name)?.isKept) asked.delete(name);
    if (!part || expected !== name) return;
    putOnPage(part);
    redraw();
  } catch (error) {
    console.warn(error);
    if (expected !== name) return;
    shown?.root.remove();
    shown = null;
    failure.hidden = false;
    failure.querySelector('[data-does="goes-back"]').hidden = wizard.isFirst;
  } finally {
    clearTimeout(waiting);
    if (expected === name) {
      waits.hidden = true;
      expected = null;
    }
  }
}

/** Shows the step the member is at. */
export function drawScreen() {
  const { screen } = wizard.here;
  if (expected === screen) return;
  if (!expected && shown?.name === screen) redraw();
  // Shown again by its button alone: a change of the setup isn't a reason to ask.
  else if (failure.hidden || failure.dataset.name !== screen) {
    failure.dataset.name = screen;
    open(screen);
  }
}

export function askAgain() {
  open(wizard.here.screen);
}

/** The action of the screen named `does`, if it has one. */
export const actionOf = (does) => shown?.actions?.[does];

/** Enter presses the main button of the screen. */
export function pressMain() {
  if (!expected) shown?.root.querySelector('[data-steps]:not([hidden]) [data-actions] .btn-primary:not(:disabled, [hidden] *)')?.click();
}

/**
 * Runs what a button does and waits for it: the main buttons are off meanwhile, and a
 * refusal is told, in the server's words or as `failureText`. `true` when it worked.
 */
export async function attempt(task, failureText) {
  if (page.dataset.busy !== undefined) return false;
  const lock = (isBusy) => {
    page.toggleAttribute('data-busy', isBusy);
    for (const button of page.querySelectorAll('[data-waits]')) button.disabled = isBusy;
  };
  lock(true);
  try {
    await task();
    return true;
  } catch (error) {
    console.warn(error);
    notices.error(error.reason || failureText);
    return false;
  } finally {
    lock(false);
  }
}
