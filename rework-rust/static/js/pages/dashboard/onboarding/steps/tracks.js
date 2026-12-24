// The first screen: the server as the bot guessed it, then what to set up. The steps
// `kind` and `tracks` share it.
import { notices } from 'kotbo/notices';
import { celebrateStep } from 'kotbo/onboarding-rewards';
import { attempt, filled, onScreen, prepare } from 'kotbo/onboarding-screens';
import { sendForm, server } from 'kotbo/onboarding-server';
import { setup, stepsOf, usualTracks, wizard } from 'kotbo/onboarding-wizard';

const EXPRESS = ['structure', 'moderation', 'greeting'];
/** What everyone goes through. */
const LEAST_MINUTES = 3;

onScreen('tracks', (root) => {
  const box = root.querySelector('.tracks');
  const said = JSON.parse(box.dataset.said);
  /** What the server has, empty when it couldn't be read: nothing is written then, nor
   * if nothing changes. */
  const saved = { language: box.dataset.language, timezone: box.dataset.timezone };
  const wanted = { ...saved };
  /** `null` until a box is touched: the usual ones then follow the kind of server. */
  let picked = null;
  /** The boxes stay folded until the member asks to choose. */
  let isChoosing = wizard.isDone('tracks') && !wizard.isExpress;

  const selection = () => picked ?? wizard.tracks;
  const moment = () => (wizard.step === 'kind' ? 'server' : isChoosing ? 'choice' : 'express');

  function drawTracks() {
    const tracks = selection();
    for (const card of root.querySelectorAll('[data-toggles]')) {
      const { toggles } = card.dataset;
      card.setAttribute('aria-pressed', String(tracks.includes(toggles)));
      card.querySelector('[data-meta]').textContent = filled(said.onb_tracks_screens, { count: stepsOf(toggles).length });
    }
    const minutes = setup.tracks.filter(({ key }) => tracks.includes(key)).reduce((total, track) => total + track.minutes, LEAST_MINUTES);
    const screens = tracks.reduce((total, track) => total + stepsOf(track).length, 0);
    root.querySelector('[data-estimate]').textContent = filled(said.onb_tracks_estimate, { minutes });
    root.querySelector('[data-count]').textContent = [
      filled(said.onb_tracks_count, { count: tracks.length, total: setup.tracks.length }),
      ...(screens ? [filled(said.onb_tracks_screens, { count: screens })] : []),
    ].join(' · ');
  }

  function redraw() {
    const { kind } = wizard;
    root.querySelector('[data-restricted]').hidden = server.template.isAdministrator ?? true;
    // A new server answers both questions at once.
    root.querySelector('[data-server]').hidden = wizard.step !== 'kind' && kind !== 'new';
    for (const part of root.querySelectorAll('[data-moment]')) part.hidden = part.dataset.moment !== moment();
    for (const choice of root.querySelectorAll('[name="server-kind"]')) choice.checked = choice.value === kind;
    const about = root.querySelector('[data-kind]');
    about.querySelector('.list-row__description').textContent = about.dataset[kind];
    drawTracks();
  }

  /** The template names its channels in the language of the server: written first. */
  async function saveServer() {
    if (await write('language')) await server.refresh();
    await write('timezone');
  }

  /** `true` when there was something to write. */
  async function write(name) {
    if (!saved[name] || wanted[name] === saved[name]) return false;
    const form = box.querySelector(`[data-writes-${name}]`);
    form.elements[name].value = wanted[name];
    await sendForm(form);
    saved[name] = wanted[name];
    return true;
  }

  const start = (tracks, options) => attempt(async () => {
    await saveServer();
    wizard.setTracks(tracks, options);
    celebrateStep();
    wizard.complete('tracks');
  }, said.onb_identity_save_failed);

  root.addEventListener('change', ({ target }) => {
    if (target.name === 'server-language') wanted.language = target.value;
    else if (target.name === 'server-timezone') wanted.timezone = target.value || wanted.timezone;
    else if (target.name === 'server-kind') {
      wizard.answer({ kind: target.value });
      if (target.value === 'existing') prepare('migration').catch(() => null);
      wizard.goTo(target.value === 'existing' ? 'kind' : 'tracks');
    }
  });

  return {
    redraw,
    actions: {
      chooses: () => {
        isChoosing = true;
        redraw();
      },
      toggles: ({ dataset: { toggles } }) => {
        const tracks = selection();
        picked = tracks.includes(toggles) ? tracks.filter((track) => track !== toggles) : [...tracks, toggles];
        redraw();
      },
      'picks-essentials': () => {
        picked = usualTracks(wizard.kind);
        redraw();
      },
      'takes-over': () => attempt(async () => {
        await saveServer();
        celebrateStep();
        wizard.complete('kind');
      }, said.onb_identity_save_failed),
      'starts-express': () => start(EXPRESS, { isExpress: true }),
      starts: () => start(selection()),
      'checks-rights': async (button) => {
        button.disabled = true;
        await server.refresh().then(
          () => notices.success(said.obx_wc_perms_refreshed),
          () => notices.error(said.obx_wc_perms_refresh_failed),
        );
        button.disabled = false;
      },
    },
  };
});
