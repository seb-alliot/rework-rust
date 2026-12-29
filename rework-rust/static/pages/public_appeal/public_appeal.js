// `/appeal/{guild_id}` (`pages/public_appeal.html`): the form the picked sanctions call
// for, what is said of each, and what is sent to the staff.
import { onPart } from 'kotbo/page';
import { dressForm } from 'kotbo/public-look';
import { answerOf, answersIn, answerWith, focusFirstWrong, mark, questionsIn, sendAnswers } from '../../shared/public/form_answers.js';
import { reasonIn } from '../../shared/server/refused_reason.js';

const root = document.querySelector('.pf-root');
const said = JSON.parse(root.dataset.said);
const part = (name) => root.querySelector(`[data-appeal-${name}]`);

function tell(place, why) {
  place.textContent = why;
  place.hidden = !why;
}

/** The look of `form`: its theme, its pictures and its welcome. */
function dress(form) {
  const { theme, accent, css } = JSON.parse(form.dataset.look);
  dressForm(root, theme, accent, css);
  if (!form.matches('form')) return;
  const { banner, logo, welcome } = form.dataset;
  for (const [picture, address, holder] of [[part('banner').firstElementChild, banner, part('banner')], [part('logo'), logo, part('logo')]]) {
    holder.hidden = !address;
    if (address) picture.src = address;
  }
  tell(part('welcome'), welcome);
}

onPart('[data-appeal-questions]:not([hidden]), span[data-appeal-questions]', dress);

onPart('[data-appeal-form]', (page) => {
  const { mustPick, most, limit } = page.dataset;
  const forms = [...page.querySelectorAll('form[data-appeal-questions]')];
  const sanctions = [...page.querySelectorAll('[data-sanction]')];
  const picked = () => sanctions.filter((sanction) => sanction.querySelector('input').checked);
  const refuse = (why) => tell(part('refusal'), why);
  /** What was answered in the forms shown so far: they may share questions. */
  const answers = {};
  let shown = forms.find((form) => !form.hidden);
  /** What the asterisks mean, when something is required. */
  const showLegend = () => { part('legend').hidden = mustPick === undefined && !shown.querySelector('[data-required]'); };
  showLegend();

  /** A warning doesn't ask what a ban asks: the forms come in the order the bot reads. */
  function showForm() {
    const kinds = picked().map(({ dataset }) => dataset.kind);
    const next = forms.find(({ dataset }) => kinds.includes(dataset.appealQuestions)) ?? forms[0];
    if (next === shown) return;
    Object.assign(answers, answersIn(shown));
    answerWith(next, answers);
    shown.hidden = true;
    next.hidden = false;
    shown = next;
    dress(shown);
    showLegend();
  }

  page.addEventListener('change', ({ target }) => {
    const sanction = target.closest('[data-sanction]');
    if (!sanction || target.type !== 'checkbox') return;
    if (picked().length > Number(most)) {
      target.checked = false;
      refuse(limit);
      return;
    }
    if (target.checked) refuse('');
    sanction.classList.toggle('pa-sanction--picked', target.checked);
    sanction.querySelector('textarea').hidden = !target.checked;
    showForm();
  });
  // Enter in a field sends nothing.
  page.addEventListener('submit', (event) => { if (event.target.matches('[data-appeal-questions]')) event.preventDefault(); });

  part('submits').addEventListener('click', ({ currentTarget: button }) => {
    if (mustPick !== undefined && !picked().length) return refuse(said.pa_select_sanction);
    const missing = questionsIn(shown).filter((question) => {
      const isMissing = question.dataset.required !== undefined && answerOf(question) === undefined;
      mark(question, isMissing ? said.pa_field_required : '');
      return isMissing;
    });
    if (missing.length) return focusFirstWrong(missing);
    const statements = Object.fromEntries(picked().map((sanction) => [sanction.dataset.sanction, sanction.querySelector('textarea').value]));
    return sendAnswers(page.querySelector('[data-sends-answers]'), { answers: { ...answers, ...answersIn(shown) }, statements }, {
      button,
      said: { sending: said.pa_sending, failed: said.pa_submit_error, unreachable: said.pa_server_unreachable },
      refuse,
    });
  });
});

// What the staff asked.
onPart('[data-appeal-response]', (form) => {
  const button = form.querySelector('[type="submit"]');
  const label = button.textContent;
  const { response } = form.elements;
  const refuse = (why) => tell(part('response-refusal'), why);
  response.addEventListener('input', () => {
    button.disabled = !response.value.trim();
    button.title = button.disabled ? button.dataset.whyNot : '';
  });
  form.addEventListener('htmx:beforeRequest', () => {
    refuse('');
    button.textContent = said.pa_sending;
  });
  form.addEventListener('htmx:afterRequest', ({ detail: { successful, xhr } }) => {
    button.textContent = label;
    if (!successful) refuse(xhr.status ? reasonIn(xhr) || said.pa_send_error : said.pa_server_unreachable);
  });
});

// The scripts of a part of the page start with it.
document.addEventListener('htmx:afterSettle', ({ target }) => target.dispatchEvent(new Event('kotbo:added', { bubbles: true })));
