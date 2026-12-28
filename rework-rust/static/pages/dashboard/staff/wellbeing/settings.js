// The settings of the cell as they are being edited: how safe they are, who
// may do what, what is left to do in each part, and the steps a cell never set
// up goes through. Saving is the form's own.
import { isEdited, markSaved } from 'kotbo/actions';
import { markdownOf } from 'kotbo/markdown';
import { onPage } from 'kotbo/page';

onPage('#wb-settings', (form, signal) => {
  const STEPS = ['team', 'direction', 'alerts', 'reports', 'summary'];

  const isOn = (name) => form.elements[name].checked;
  const picked = (name) => form.querySelectorAll(`input[type="hidden"][name="${name}"]`).length;
  const roles = (name) => form.elements[name].selectedOptions.length;
  const alerts = (code) => form.querySelector(`[name="alertEvents"][value="${code}"]`).checked;
  const hasTeam = () => picked('teamUserIds') > 0 || roles('teamRoleIds') > 0;
  const isAlerted = () => Boolean(form.elements.alertChannelId.value) || picked('alertUserIds') > 0;

  /** What a careful cell has set; reports and distress count only once turned on, since nobody would hear of them. */
  function checks() {
    return {
      // Someone else than the owner may give a role of Discord: names are safer.
      named_members: picked('teamUserIds') > 0 && roles('teamRoleIds') === 0,
      two_keys: isOn('breakGlassApproval'),
      require_reason: isOn('requireReason'),
      alerts: isAlerted(),
      backup: picked('backupUserId') > 0,
      review: !form.querySelector('#wb-section-review [data-review-due]'),
      ...(isOn('reportEnabled') && { reports_noticed: alerts('REPORT') && isAlerted() }),
      ...(isOn('distressWatch') && { distress_noticed: alerts('DISTRESS') && isAlerted() }),
    };
  }

  function showScore() {
    const held = checks();
    for (const check of form.querySelectorAll('[data-check]')) {
      const isOk = held[check.dataset.check];
      check.hidden = isOk === undefined;
      check.dataset.is = isOk ? 'ok' : 'ko';
      check.querySelector('[data-check-said]').textContent = isOk ? check.dataset.okText : check.dataset.koText;
    }
    const all = Object.values(held);
    const ok = all.filter(Boolean).length;
    const score = Math.round((ok / all.length) * 100);
    const figure = form.querySelector('[data-score-figure]');
    figure.textContent = score;
    figure.dataset.tone = score >= 80 ? 'good' : score >= 50 ? 'fair' : 'poor';
    const said = form.querySelector('[data-score-said]');
    said.textContent = said.dataset.text.replace('{ok}', ok).replace('{total}', all.length);
  }

  /** The direction and the owner read under an emergency access only, which a second person approves if asked. */
  function showWho() {
    const who = form.querySelector('[data-who]').dataset;
    const counted = (members, roleCount) => who.count.replace('{members}', members).replace('{roles}', roleCount);
    form.querySelector('[data-who-count="team"]').textContent = counted(picked('teamUserIds'), roles('teamRoleIds'));
    form.querySelector('[data-who-count="direction"]').textContent = counted(picked('directorUserIds'), roles('directorRoleIds'));
    for (const read of form.querySelectorAll('[data-emergency-read]')) read.textContent = isOn('breakGlassApproval') ? who.emergencyTwoKeys : who.emergency;
    form.querySelector('[data-who-backup]').hidden = picked('backupUserId') === 0;
  }

  function showParts() {
    const todo = { team: !hasTeam(), alerts: !isAlerted() };
    for (const [section, isTodo] of Object.entries(todo)) form.querySelector(`#wb-section-${section} [data-todo]`).hidden = !isTodo;
    form.querySelector('[data-unnoticed="reports"]').hidden = !(isOn('reportEnabled') && !(alerts('REPORT') && isAlerted()));
    form.querySelector('[data-unnoticed="signals"]').hidden = !(isOn('distressWatch') && !(alerts('DISTRESS') && isAlerted()));
    // Turning off a running cell waits a day.
    form.querySelector('[data-off-later]').hidden = !('wasOn' in form.dataset && !isOn('enabled'));
    const row = form.querySelector('[data-enabled-row]');
    row.querySelector('.settings-row__description').textContent = isOn('enabled') ? row.dataset.on : row.dataset.off;
    for (const event of form.querySelectorAll('[name="alertEvents"]')) event.closest('li').querySelector('.wb-alerts__shown')?.classList.toggle('wb-alerts__shown--off', !event.checked);
  }

  /** The step of the setup shown: its part alone, or all of it at a glance. */
  function showStep() {
    const isSetup = 'setup' in form.dataset;
    const at = Number(form.dataset.setup ?? 0);
    const step = STEPS[at];
    for (const part of form.querySelectorAll('[data-in-setup]')) part.dataset.shown = isSetup;
    for (const section of form.querySelectorAll('.wb-section')) {
      const of = section.id.slice('wb-section-'.length);
      if (isSetup) section.open = of === step;
      section.dataset.shown = !isSetup || of === step;
    }
    form.querySelector('.wb-settings__top').dataset.shown = !isSetup || step === 'summary';
    if (!isSetup) return;
    for (const button of form.querySelectorAll('[data-step]')) {
      if (Number(button.dataset.step) === at) button.setAttribute('aria-current', 'step');
      else button.removeAttribute('aria-current');
      const done = { team: hasTeam(), alerts: isAlerted(), direction: true, reports: true }[button.dataset.stepOf];
      button.querySelector('[data-step-done]').hidden = !done;
    }
    for (const only of form.querySelectorAll('[data-step-only]')) only.hidden = only.dataset.stepOnly !== step;
    form.querySelector('[data-setup-does="back"]').hidden = at === 0;
    form.querySelector('[data-setup-does="next"]').hidden = step === 'summary';
    const turnsOn = form.querySelector('[data-setup-does="turn-on"]');
    turnsOn.hidden = step !== 'summary';
    turnsOn.disabled = !hasTeam();
    form.querySelector('[data-team-missing]').hidden = hasTeam();
  }

  function show() {
    showScore();
    showWho();
    showParts();
    showStep();
  }

  form.addEventListener('input', show);
  form.addEventListener('change', show);
  form.addEventListener('click', ({ target }) => {
    const fixes = target.closest('[data-fixes]');
    if (fixes) {
      const section = document.getElementById(`wb-section-${fixes.dataset.fixes}`);
      section.open = true;
      section.scrollIntoView({ behavior: 'smooth', block: 'start' });
      return;
    }
    const step = target.closest('[data-step]');
    const does = target.closest('[data-setup-does]')?.dataset.setupDoes;
    if (step) form.dataset.setup = step.dataset.step;
    else if (does === 'skip') delete form.dataset.setup;
    else if (does === 'back') form.dataset.setup = Number(form.dataset.setup) - 1;
    else if (does === 'next') form.dataset.setup = Number(form.dataset.setup) + 1;
    else return;
    show();
  });

  // The part of the review is drawn again once confirmed: it stays as it was.
  let isReviewOpen = false;
  document.addEventListener('htmx:beforeSwap', () => {
    isReviewOpen = document.getElementById('wb-section-review').open;
  }, { signal });
  form.addEventListener('kotbo:added', ({ target }) => {
    if (target.id !== 'wb-section-review') return;
    target.open = isReviewOpen;
    show();
  });

  // What the bot would post, as Discord shows it.
  for (const message of form.querySelectorAll('[data-markdown]')) message.replaceChildren(markdownOf(message.textContent));
  // The button it turns off is no edit.
  const wasEdited = isEdited(form);
  show();
  if (!wasEdited) markSaved(form);
});
