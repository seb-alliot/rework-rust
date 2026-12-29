// `/form/{id}` (`pages/public_form.html`): shows one section at a time, checks the
// answers and sends them.
import { dressForm, filled } from 'kotbo/public-look';
import { answerOf, answersIn, focusFirstWrong, mark, questionsIn, sendAnswers } from '../../shared/public/form_answers.js';

const root = document.querySelector('.pf-root');
const said = JSON.parse(root.dataset.said);
const part = (name) => root.querySelector(`[data-form-${name}]`);
const { theme, accent, css } = JSON.parse(root.dataset.look);
dressForm(root, theme, accent, css);

const form = part('answers');
const sections = form ? [...form.querySelectorAll('[data-section]')] : [];
let section = 0;

function refuse(why) {
  part('refusal').textContent = why;
  part('refusal').hidden = !why;
}

/** What is wrong with the answer to `question`; empty when nothing is. */
function wrongWith(question) {
  const answer = answerOf(question);
  const { kind, required, least, most } = question.dataset;
  if (answer === undefined) return required === undefined ? '' : said.pfm_required;
  if (kind === 'email' && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(answer)) return said.pfm_invalid_email;
  if (kind !== 'number') return '';
  if (most && Number(answer) > Number(most)) return filled(said.pfm_max, { value: most });
  return least && Number(answer) < Number(least) ? filled(said.pfm_min, { value: least }) : '';
}

function check() {
  const wrongs = questionsIn(sections[section]).filter((question) => {
    const why = wrongWith(question);
    mark(question, why);
    return why;
  });
  focusFirstWrong(wrongs);
  return !wrongs.length;
}

/** An answer may send to another section than the next one. */
function sectionAfter() {
  for (const question of questionsIn(sections[section])) {
    const answer = answerOf(question);
    const lead = JSON.parse(question.dataset.leads ?? '[]').find(({ value }) => value === answer);
    if (lead) return lead.targetSectionIndex;
  }
  return section + 1;
}

function drawBar() {
  const bar = part('bar');
  if (!bar) return;
  bar.style.setProperty('width', `${Math.round(((section + 1) / bar.dataset.formBar) * 100)}%`);
  part('step').textContent = `${section + 1} / ${bar.dataset.formBar}`;
}

function show(at) {
  section = at;
  for (const one of root.querySelectorAll('[data-section]')) one.hidden = Number(one.dataset.section) !== at;
  const isLast = at === sections.length - 1;
  drawBar();
  part('privacy').hidden = !isLast;
  part('back').hidden = at === 0;
  part('next').textContent = isLast ? said.pfm_submit : said.pfm_next;
  scrollTo({ top: 0, behavior: 'smooth' });
}

function goOn() {
  if (part('next').disabled || !check()) return;
  const next = sectionAfter();
  if (sections[next]) return show(next);
  sendAnswers(root.querySelector('[data-sends-answers]'), { answers: answersIn(form) }, {
    button: part('next'),
    said: { sending: said.pfm_sending, failed: said.pfm_send_failed, unreachable: said.pfm_network },
    refuse,
  });
}

drawBar();
if (form) {
  part('next').addEventListener('click', goOn);
  part('back').addEventListener('click', () => show(section - 1));
  // Enter in a field sends nothing.
  form.addEventListener('submit', (event) => event.preventDefault());
}
