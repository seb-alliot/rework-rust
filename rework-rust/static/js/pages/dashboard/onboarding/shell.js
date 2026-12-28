// What is around the screens of the setup: the header, how far the member is, and the
// ways out. The screens are `screens.js`, their steps `steps/<name>.js`.
import { notices } from 'kotbo/notices';
import { sound } from 'kotbo/onboarding-rewards';
import { settleSaves } from 'kotbo/onboarding-saves';
import { actionOf, askAgain, drawScreen, prepare, pressMain } from 'kotbo/onboarding-screens';
import { sendForm, server } from 'kotbo/onboarding-server';
import { setup, wizard } from 'kotbo/onboarding-wizard';
import { onPage } from 'kotbo/page';
import { openPage } from 'kotbo/show';

/** Where Enter has a use of its own. */
const OWN_ENTER = 'a, button, input, textarea, select, summary, [contenteditable="true"], [role="dialog"], dialog';

onPage('[data-onboarding]', (page, signal) => {
  const part = (name) => page.querySelector(`[data-${name}]`);
  const button = (does) => page.querySelector(`.onboarding__header [data-does="${does}"]`);

  const made = (tag, dataset = {}) => {
    const element = document.createElement(tag);
    Object.assign(element.dataset, dataset);
    return element;
  };

  /** The steps kept, by phase: one without any isn't shown. */
  function drawProgress() {
    const { steps, index, here } = wizard;
    const phaseOf = new Map(setup.steps.map(({ key, phase }) => [key, phase]));
    part('phases').replaceChildren(...setup.phases.flatMap(({ key }) => {
      const bars = steps.flatMap((step, at) => (phaseOf.get(step) === key ? [made('i', { place: at < index ? 'done' : at === index ? 'here' : 'next' })] : []));
      if (!bars.length) return [];
      const phase = made('span');
      phase.style.flexGrow = bars.length;
      phase.append(...bars);
      return [phase];
    }));
    part('phase').textContent = setup.phases.find(({ key }) => key === here.phase).label;
    part('step-name').textContent = `${here.label} · ${index + 1}/${steps.length}`;
  }

  function drawSound() {
    const toggle = button('toggles-sound');
    const label = sound.isOn ? toggle.dataset.whenOn : toggle.dataset.whenOff;
    toggle.setAttribute('aria-pressed', String(sound.isOn));
    toggle.setAttribute('aria-label', label);
    toggle.title = label;
  }

  function draw() {
    if (signal.aborted || page.dataset.view !== 'steps') return;
    drawProgress();
    button('edits-tracks').hidden = wizard.here.phase === 'discovery';
    button('defers').hidden = wizard.step === 'checkout';
    drawScreen();
  }

  /** What the bot sees decides which steps are kept, and where to start. */
  function start({ structured, maturity, applied, plan, matches }) {
    wizard.answer({ structured });
    if (!wizard.isKindKnown) wizard.answer({ kind: maturity.maturity === 'established' ? 'existing' : 'new' });
    if (wizard.step === 'kind' && wizard.kind === 'new') wizard.goTo('tracks');
    // Slow: read while the member is on the first screen.
    if (wizard.kind === 'existing') prepare('migration').catch(() => null);
    // Laid out already. Stopped midway, it is still offered, for what is missing.
    if (applied && plan.every(({ kind, key }) => kind === 'module' || matches[key])) wizard.resumeAfter('structure');
  }

  async function open() {
    page.dataset.view = 'loading';
    try {
      await server.refresh();
      if (signal.aborted) return;
      start(server.template);
      page.dataset.view = 'steps';
      draw();
    } catch (error) {
      console.warn(error);
      if (signal.aborted) return;
      if (error.status === 403) {
        // The notice is still there on the next page. Trying again would change nothing.
        notices.error(error.reason || setup.said.obx_forbidden);
        openPage('/servers');
        return;
      }
      part('failure').textContent = error.reason || setup.said.obx_load_failed;
      page.dataset.view = 'failed';
    }
  }

  /** Leaves for the dashboard, which offers to finish. */
  async function defer(asked) {
    asked.disabled = true;
    try {
      await settleSaves();
      // Sent later, it would erase that the setup is put off.
      await wizard.saveNow();
      if (signal.aborted) return;
      // Its answer opens the dashboard.
      await sendForm(document.getElementById('onboarding-defer'));
    } catch (error) {
      console.warn(error);
      if (!signal.aborted) notices.error(error.reason || setup.said.obx_wc_defer_failed);
    } finally {
      asked.disabled = false;
    }
  }

  /** Those any screen may use too. */
  const ACTIONS = {
    'opens-again': open,
    'asks-again': askAgain,
    'goes-back': () => wizard.back(),
    skips: () => wizard.next(),
    'edits-tracks': () => wizard.goTo('tracks'),
    defers: defer,
    'toggles-sound': () => {
      sound.toggle();
      drawSound();
    },
  };

  page.addEventListener('click', ({ target }) => {
    const asked = target.closest('[data-does]');
    if (asked) (actionOf(asked.dataset.does) ?? ACTIONS[asked.dataset.does])?.(asked);
  });

  document.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' || event.repeat || event.defaultPrevented) return;
    if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey || event.target.closest?.(OWN_ENTER)) return;
    pressMain();
  }, { signal });

  drawSound();
  wizard.follow(draw);
  open();
});
