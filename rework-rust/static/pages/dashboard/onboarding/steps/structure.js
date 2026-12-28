// The only time the bot is seen at work on the server: what it is about to make, it
// making it, what it made.
import { countUp } from 'kotbo/onboarding-count-up';
import { startSequence } from 'kotbo/onboarding-build-sequence';
import {
  adoptionsFrom, alreadyPresent, buildSequence, defaultMapping, defaultsMapping, mappingTally, selectionFor, selectionFrom, summarize,
} from 'kotbo/onboarding-mapping';
import { celebrateFinale } from 'kotbo/onboarding-rewards';
import { attempt, filled, onScreen } from 'kotbo/onboarding-screens';
import { sendForm, server } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';
import { notices } from 'kotbo/notices';

/** What the bot would do now. */
function planned() {
  const { plan, defaults, present, inventory, canCreateChannels, applied } = server.template;
  const { kind, theme } = wizard;
  // Settled one by one, or only by the purpose of the server.
  const isMapped = wizard.isStructured && Object.keys(wizard.mapping).length > 0;
  const decisions = isMapped ? wizard.mapping : defaultsMapping(defaults, selectionFor(plan, 'new', theme, []));
  const isAdopted = ({ key }) => decisions[key]?.mode === 'adopt';
  // What is adopted is selected too: the bot uses it then.
  const selection = isMapped
    ? selectionFrom(plan, decisions)
    : [...new Set([...selectionFor(plan, kind, theme, present), ...Object.keys(decisions)])];
  const created = plan.filter((item) => item.kind !== 'module' && selection.includes(item.key) && !isAdopted(item));
  const figures = summarize(plan, selection.filter((key) => !isAdopted({ key })));

  const nameOf = (item) => {
    const { id } = decisions[item.key];
    return [...inventory.channels, ...inventory.roles].find((one) => one.id === id)?.name ?? item.name;
  };
  const there = isMapped
    ? plan.filter((item) => item.kind !== 'module' && isAdopted(item)).map(nameOf)
    : alreadyPresent(plan, theme, present).map(({ name }) => name);

  return {
    isMapped,
    selection,
    adopt: adoptionsFrom(decisions),
    sequence: buildSequence(plan, selection, decisions),
    created: created.map(({ name }) => name),
    there,
    figures,
    tally: isMapped ? { ...mappingTally(plan, decisions), modules: figures.modules } : null,
    isBlocked: !canCreateChannels && (isMapped ? created.length : figures.channels) > 0,
    // Laid out, and nothing was asked for since.
    isFinished: Boolean(applied) && (!isMapped || !created.length),
  };
}

/** What the bot made, of all it answers for. */
function countBuilt({ items, modules, preparedModules }) {
  const made = items.filter(({ created }) => created);
  const roles = made.filter(({ key }) => key.startsWith('role.') || key === 'captcha.role').length;
  const categories = made.filter(({ key }) => key.endsWith('.category')).length;
  return { roles, categories, channels: made.length - roles - categories, modules: modules.length + preparedModules.length };
}

onScreen('structure', (root) => {
  const screen = root.querySelector('[data-steps]');
  const usualLayout = screen.dataset.layout;
  const said = JSON.parse(root.querySelector('[data-structure]').dataset.said);
  const part = (name) => root.querySelector(`[data-${name}]`);
  let phase = 'plan';
  /** The mapping is what the button of this screen proposed. */
  let isDetected = false;

  function row(model, name) {
    const line = root.querySelector(`template[data-row="${model}"]`).content.cloneNode(true);
    line.querySelector('[data-name]').textContent = name;
    return line;
  }

  function drawHead({ isMapped }) {
    const which = isMapped ? 'mapped' : wizard.kind;
    root.querySelector('.onboarding-screen__head h1').textContent = said[`obx_st_title_${which}`];
    root.querySelector('.onboarding-screen__lead').textContent = said[`obx_st_lead_${which}`];
    root.querySelector('[data-does="applies"] .onboarding-action__label').textContent = isMapped
      ? said.obx_apply
      : wizard.kind === 'existing' ? said.obx_st_complete : said.obx_st_apply;
  }

  function drawDetected({ isMapped }) {
    const { inventory, matches } = server.template;
    const count = Object.keys(matches).length;
    const isApplied = isMapped && isDetected;
    part('detected').hidden = !count || !(inventory.channels.length || inventory.roles.length) || (isMapped && !isDetected);
    part('detected-title').textContent = filled(said.obx_st_autodetect_title, { count });
    part('when-detected').hidden = !isApplied;
    part('when-not-detected').hidden = isApplied;
  }

  function drawFigures(name, figures) {
    const box = root.querySelector(`[data-figures="${name}"]`);
    box.hidden = !figures;
    for (const place of box.querySelectorAll('[data-figure]')) place.textContent = figures?.[place.dataset.figure] ?? 0;
  }

  function drawPreview({ isMapped, created, there }) {
    part('to-create').replaceChildren(...created.map((name) => row('new', name)));
    part('there').hidden = !there.length;
    part('when-mapped').hidden = !isMapped;
    part('when-not-mapped').hidden = isMapped;
    part('present').replaceChildren(...there.map((name) => row(isMapped ? 'linked' : 'there', name)));
  }

  function redraw() {
    const isPlan = phase === 'plan';
    screen.dataset.layout = isPlan ? usualLayout : 'stage';
    for (const one of root.querySelectorAll('[data-phase]')) one.hidden = one.dataset.phase !== phase;
    root.querySelector('[data-does="goes-back"]').hidden = !isPlan || wizard.isFirst;

    const now = planned();
    part('to-apply').hidden = !isPlan || now.isFinished;
    part('to-continue').hidden = phase !== 'built' && !(isPlan && now.isFinished);
    if (!isPlan) return;
    for (const preset of root.querySelectorAll('[data-picks]')) preset.setAttribute('aria-pressed', String(preset.dataset.picks === wizard.theme));
    drawHead(now);
    drawDetected(now);
    drawFigures('matched', now.tally);
    drawFigures('made', now.tally ? null : now.figures);
    drawPreview(now);
    part('already').hidden = !server.template.applied;
    part('blocked').hidden = !now.isBlocked || now.isFinished;
    root.querySelector('[data-does="applies"]').disabled = now.isBlocked;
  }

  function enter(next) {
    phase = next;
    redraw();
  }

  async function applies() {
    const { selection, adopt, sequence, isBlocked } = planned();
    if (isBlocked || phase !== 'plan') return;
    // Modules alone have nothing to show.
    let shown = null;
    const isDone = await attempt(async () => {
      if (sequence.length) {
        enter('building');
        shown = startSequence(part('build-sequence'), sequence);
      }
      const form = root.querySelector('[data-lays-out]');
      form.elements.selection.value = JSON.stringify(selection);
      form.elements.adopt.value = JSON.stringify(adopt);
      const answer = await sendForm(form);
      server.built = countBuilt(answer);
      for (const warning of answer.warnings) notices.info(warning);
    }, said.onb_structure_save_failed);

    // Stopped midway or not, part of it is there: it isn't to be offered again.
    const reread = server.refresh().catch((error) => console.warn(error));
    if (!isDone) {
      shown?.stop();
      await reread;
      enter('plan');
      return;
    }
    await Promise.all([reread, shown?.finish()]);
    wizard.markDone('structure');
    if (!root.isConnected) return;
    if (!shown) {
      wizard.complete('structure');
      return;
    }
    enter('built');
    for (const number of root.querySelectorAll('[data-counts]')) countUp(number, server.built[number.dataset.counts]);
    celebrateFinale();
  }

  return {
    redraw,
    actions: {
      picks({ dataset: { picks } }) {
        isDetected = false;
        wizard.answer({ theme: picks });
      },
      detects() {
        isDetected = true;
        wizard.answer({ mapping: defaultMapping(server.template, wizard.theme, {}), structured: true });
      },
      applies,
      continues: () => wizard.complete('structure'),
    },
  };
});
