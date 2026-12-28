// The cell in figures. They are counted again each time the tab opens: it
// costs the bot one question.
import { onPage } from 'kotbo/page';
import { readOrNull } from 'kotbo/read';
import { applyComputedStyles } from 'kotbo/styles';
import { shownTab } from './shown_tab.js';

onPage('.wb-review#wb-review', (review, signal) => {
  let wasShown = false;
  let asked = 0;

  async function readReview() {
    const mine = ++asked;
    const answer = await readOrNull(`${location.pathname}?part=review`, { as: 'part' });
    if (mine !== asked || signal.aborted) return;
    if (!answer?.firstElementChild) {
      // The figures read before stay; without any, the page says why.
      if (review.querySelector('[aria-busy]')) {
        const why = document.createElement('p');
        why.className = 'wb-note';
        why.textContent = review.dataset.failed;
        review.replaceChildren(why);
      }
      return;
    }
    review.replaceChildren(answer);
    applyComputedStyles(review);
  }

  function follow() {
    const isShown = shownTab() === 'stats';
    if (isShown && !wasShown) readReview();
    wasShown = isShown;
  }

  // The tabs' own script has picked the tab by now or does it next.
  document.addEventListener('click', () => queueMicrotask(follow), { signal });
  document.addEventListener('keyup', follow, { signal });
  follow();
});
