// The public pages of an event. A quiz: `[data-answers]` holds where the answers
// go and its `[data-option]` give one. What fails is said in the
// `[data-event-failed]` of the page.
import { show } from 'kotbo/live-parts';
import { send } from 'kotbo/send';

const SAID_FOR = 5000;
const place = document.querySelector('[data-event-failed]');
let hiding;

function fail(why) {
  clearTimeout(hiding);
  place.textContent = why || place.dataset.eventFailed;
  place.hidden = false;
  hiding = setTimeout(() => { place.hidden = true; }, SAID_FOR);
}

document.addEventListener('kotbo:image-failed', () => fail());

let isSending = false;
document.addEventListener('click', async ({ target }) => {
  const option = target.closest('button[data-option]');
  if (!option || isSending) return;
  const { answers, question } = option.closest('[data-answers]').dataset;
  isSending = true;
  option.setAttribute('aria-busy', 'true');
  try {
    await send('POST', answers, { questionId: question, optionIndex: Number(option.dataset.option) });
  } catch ({ reason }) {
    fail(reason);
  } finally {
    isSending = false;
    option.removeAttribute('aria-busy');
  }
  await show(location.href, { isAsked: false });
});
