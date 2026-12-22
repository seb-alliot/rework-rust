// The cell in figures. They are counted again each time the tab opens: it
// costs the bot one question.
import { applyComputedStyles } from 'kotbo/styles';
import { shownTab } from './shown_tab.js';

const review = document.getElementById('wb-review');
let wasShown = false;
let asked = 0;

async function read() {
  const mine = ++asked;
  let answer;
  try {
    const response = await fetch(`${location.pathname}?${new URLSearchParams({ part: 'review' })}`);
    answer = response.ok && await response.text();
  } catch { /* Said below. */ }
  if (mine !== asked) return;
  if (!answer) {
    // The figures read before stay; without any, the page says why.
    if (review.querySelector('[aria-busy]')) {
      const why = document.createElement('p');
      why.className = 'wb-note';
      why.textContent = review.dataset.failed;
      review.replaceChildren(why);
    }
    return;
  }
  // Written by the page's own server.
  review.innerHTML = answer;
  applyComputedStyles(review);
}

function follow() {
  const isShown = shownTab() === 'stats';
  if (isShown && !wasShown) read();
  wasShown = isShown;
}

if (review) {
  // The tabs' own script has picked the tab by now or does it next.
  document.addEventListener('click', () => queueMicrotask(follow));
  document.addEventListener('keyup', follow);
  follow();
}
