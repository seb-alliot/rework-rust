// The messages of the sanctioned found on Discord: those of one channel shown alone, the
// ones ticked counted. The server finds them and makes the transcripts; asking it again
// at each channel would have the bot search the whole server again.
import { onPart } from 'kotbo/page';
import { markdownOf } from 'kotbo/markdown';

const FORM = '.sc-discord__messages';

const boxesOf = (part) => [...part.querySelectorAll('input[name="messages"]')];

function follow(form) {
  const shown = [...form.querySelectorAll('[data-message-of]:not([hidden])')].flatMap(boxesOf);
  const counts = { shown: shown.length, picked: boxesOf(form).filter((box) => box.checked).length };
  for (const place of form.querySelectorAll('[data-counts]')) {
    const count = counts[place.dataset.counts];
    place.textContent = (count > 1 ? place.dataset.other : place.dataset.one).replace('{count}', count);
  }
  form.querySelector('[data-transcribes]').disabled = counts.picked === 0;
  const picks = form.querySelector('[data-picks-shown]');
  if (picks) picks.textContent = shown.length && shown.every((box) => box.checked) ? picks.dataset.drops : picks.dataset.picks;
}

function showChannel(form, button) {
  const wanted = button.dataset.showsChannel;
  for (const message of form.querySelectorAll('[data-message-of]')) message.hidden = Boolean(wanted) && message.dataset.messageOf !== wanted;
  for (const each of form.querySelectorAll('[data-shows-channel]')) {
    each.classList.toggle('is-on', each === button);
    each.setAttribute('aria-pressed', String(each === button));
  }
}

function pickShown(form) {
  const shown = [...form.querySelectorAll('[data-message-of]:not([hidden])')].flatMap(boxesOf);
  const isPicked = !shown.every((box) => box.checked);
  for (const box of shown) box.checked = isPicked;
}

onPart(FORM, (form) => {
  for (const text of form.querySelectorAll('[data-proof-text]')) text.replaceChildren(markdownOf(text.textContent));
  form.addEventListener('change', () => follow(form));
  form.addEventListener('click', ({ target }) => {
    const channel = target.closest('[data-shows-channel]');
    if (channel) showChannel(form, channel);
    else if (target.closest('[data-picks-shown]')) pickShown(form);
    else if (target.closest('[data-searches-again]')) return searchAgain();
    else return;
    follow(form);
  });
  follow(form);
});

const say = (error) => { document.getElementById('sc-discord-error').textContent = error; };
/** The search waits behind what it found. */
function searchAgain() {
  document.getElementById('sc-discord-found').replaceChildren();
  say('');
}
document.addEventListener('click', ({ target }) => {
  if (!target.closest('[data-opens="sc-discord"]')) return;
  document.getElementById('sc-discord-search').reset();
  searchAgain();
});
document.addEventListener('htmx:beforeRequest', ({ target }) => target.id === 'sc-discord-search' && say(''));
