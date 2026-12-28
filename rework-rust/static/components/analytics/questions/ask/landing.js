// The report of a question leads to its view: the page goes down to it.
const LANDED_KEY = 'kotbo:analytics-landed';

/** The view opened next is circled. */
export function willLand() {
  try { sessionStorage.setItem(LANDED_KEY, '1'); } catch { /* storage refused: the view isn't circled */ }
}

/** Goes down to the view a report led to, and circles it a moment. */
export function land() {
  try {
    if (!sessionStorage.getItem(LANDED_KEY)) return;
    sessionStorage.removeItem(LANDED_KEY);
  } catch {
    return;
  }
  const block = document.querySelector('.anx-block');
  if (!block) return;
  const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches;
  // The bar of the categories and its filters stay stuck on top.
  block.classList.add('ask-landing');
  block.scrollIntoView({ behavior: isStill ? 'auto' : 'smooth', block: 'start' });
  // The first block of the view, circled inwards: outwards, the page would crop it.
  const target = block.children[1] ?? block;
  target.classList.add('ask-landed');
  target.addEventListener('animationend', () => target.classList.remove('ask-landed'), { once: true });
}
