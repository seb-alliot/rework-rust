// The last screen: what was set up, read again from the answers, then the plan, a code,
// or the way out. The server decides which of them it offers.
import { countUp } from 'kotbo/onboarding-count-up';
import { dormantModules } from 'kotbo/onboarding-mapping';
import { applyExpress } from 'kotbo/onboarding-quick-setup';
import { celebrateFinale } from 'kotbo/onboarding-rewards';
import { settleSaves } from 'kotbo/onboarding-saves';
import { askAgain, attempt, filled, onScreen } from 'kotbo/onboarding-screens';
import { sendForm, server } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';
import { notices } from 'kotbo/notices';

/** An activation code. Any other is one of referral, which the bot reads with the
 * payment. */
const ACTIVATION = /^KB-/i;
/** The lines come one after the other, once the figures have climbed. */
const FIRST_LINE = 700;
const NEXT_LINE = 70;

/** Asked again after a code: the member has already arrived. */
let isAskedAgain = false;

onScreen('checkout', (root) => {
  const box = root.querySelector('[data-checkout]');
  const said = JSON.parse(box.dataset.said);
  const part = (name) => box.querySelector(`[data-${name}]`);
  const form = (name) => box.querySelector(`#onboarding-${name}`);
  const lines = [...box.querySelectorAll('[data-line]')];
  const field = box.querySelector('#setup-code');
  const { built } = server;
  let isChecking = false;

  /** What a line counts, for those that do. */
  const counted = { animation: () => wizard.answers.questKeys, staff: () => wizard.answers.staffRoleIds };

  function drawLines() {
    // Only what was really settled: a step may have been skipped.
    const settled = lines.filter(({ dataset: { line } }) => (line === 'structure' ? built : wizard.isDone(line)));
    for (const line of lines) line.hidden = !settled.includes(line);
    settled.forEach((line, at) => {
      line.style.animationDelay ||= `${FIRST_LINE + at * NEXT_LINE}ms`;
      const { line: step } = line.dataset;
      const value = line.querySelector('[data-value]');
      value.textContent = step === 'economy' && wizard.answers.currencyName
        ? wizard.answers.currencyName
        : filled(value.dataset.value, { count: counted[step]?.()?.length ?? 0 });
    });
    part('lines').hidden = !settled.length;
    return settled.length;
  }

  /** How many things changed on the server, rather than how many screens were seen. */
  function drawCount(settled) {
    const { shopKeys, questKeys } = wizard.answers;
    const made = built ? built.roles + built.categories + built.channels + built.modules : 0;
    const count = made + settled + (shopKeys?.length ?? 0) + (questKeys?.length ?? 0);
    part('settings-count').textContent = filled(said.onb_recap_settings, { count, minutes: wizard.minutes });
  }

  /** What stays off, its channel put aside. */
  function drawDormant() {
    const modules = server.template ? dormantModules(server.template.plan, wizard.mapping) : [];
    part('dormant').hidden = !modules.length;
    part('dormant-modules').replaceChildren(...modules.map(({ name, because }) => {
      const card = part('dormant-module').content.cloneNode(true);
      card.querySelector('[data-name]').textContent = name;
      card.querySelector('[data-because]').textContent = filled(said.obx_rc_because, { name: because });
      return card;
    }));
  }

  function drawTracks() {
    const { tracks } = wizard;
    let left = 0;
    for (const row of box.querySelectorAll('[data-left-track]')) {
      row.hidden = tracks.includes(row.dataset.leftTrack);
      if (!row.hidden) left += 1;
    }
    part('missing').hidden = !left;
    part('missing-count').textContent = left;

    const paid = [...box.querySelectorAll('[data-paid-track]')];
    for (const chip of paid) chip.hidden = !tracks.includes(chip.dataset.paidTrack);
    if (paid.length) part('paid-tracks').hidden = paid.every(({ hidden }) => hidden);
  }

  function drawCode() {
    const button = box.querySelector('[data-does="applies-code"]');
    const isEmpty = !field.value.trim();
    field.readOnly = button.disabled = isChecking;
    part('when-idle').hidden = isChecking;
    part('when-checking').hidden = !isChecking;
    // Still there to be pressed: it then says what is missing.
    button.setAttribute('aria-disabled', String(isEmpty));
    button.title = isEmpty ? button.dataset.whyEmpty : '';
  }

  function openCode(isOpen) {
    part('code-box').hidden = !isOpen;
    box.querySelector('[data-does="opens-code"]').hidden = isOpen;
    if (isOpen) field.focus();
  }

  function keepReferral(code) {
    form('checkout').elements.referral_code.value = code;
    const note = part('referral');
    // Without a trial, a referral gives nothing: the bot says why once it is sent.
    if (note) {
      note.hidden = false;
      part('referral-said').textContent = filled(note.dataset.referral, { code });
    }
    openCode(false);
  }

  async function applyCode() {
    if (isChecking) return;
    const code = field.value.trim();
    if (!code) {
      notices.info(box.querySelector('[data-does="applies-code"]').dataset.whyEmpty);
      return;
    }
    if (!ACTIVATION.test(code)) {
      keepReferral(code.toUpperCase());
      return;
    }
    isChecking = true;
    drawCode();
    try {
      await sendForm(form('activation'));
      notices.success(said.onb_checkout_code_activated);
      // Nothing is left to pay: the server draws the screen again.
      if (root.isConnected) {
        isAskedAgain = true;
        askAgain();
      }
    } catch (error) {
      console.warn(error);
      notices.error(error.reason || said.onb_checkout_code_failed);
    } finally {
      isChecking = false;
      drawCode();
    }
  }

  /** Nothing is to be lost by leaving the setup, even to pay. */
  async function settle() {
    if (!(await settleSaves())) throw Object.assign(new Error('some saves of the setup failed'), { reason: said.onb_save_pending_failed });
  }

  if (field) {
    field.addEventListener('input', drawCode);
    field.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter') return;
      // Its form would be sent, even with a referral code.
      event.preventDefault();
      applyCode();
    });
    drawCode();
  }
  part('figures').hidden = !built;
  if (built) for (const number of box.querySelectorAll('[data-counts]')) countUp(number, built[number.dataset.counts]);
  if (!isAskedAgain) {
    if (wizard.isExpress) applyExpress();
    celebrateFinale();
  }
  isAskedAgain = false;

  return {
    redraw() {
      drawCount(drawLines());
      drawDormant();
      drawTracks();
    },
    actions: {
      adds: ({ dataset: { track } }) => wizard.setTracks([...wizard.tracks, track], { toFirstOf: track }),
      picks({ dataset: { picks } }) {
        form('checkout').elements.interval.value = picks;
        for (const choice of box.querySelectorAll('[data-picks]')) choice.setAttribute('aria-pressed', String(choice.dataset.picks === picks));
        for (const price of box.querySelectorAll('[data-interval]')) price.hidden = price.dataset.interval !== picks;
      },
      'opens-code': () => openCode(true),
      'applies-code': applyCode,
      pays: () => attempt(async () => {
        await settle();
        // Its answer opens the page of Stripe.
        await sendForm(form('checkout'));
      }, said.obx_co_checkout_failed),
      finishes: () => attempt(async () => {
        await settle();
        // Its answer opens the dashboard.
        await sendForm(form('finish'));
        wizard.markDone('checkout');
      }, said.onb_checkout_save_failed),
    },
  };
});
