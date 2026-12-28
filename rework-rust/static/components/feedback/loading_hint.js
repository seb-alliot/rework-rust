// `components/feedback/loading_hint.html`: its texts, one by one, until what is awaited
// takes its place.
import { onPart } from 'kotbo/page';

onPart('[data-loading-hint]', (hint) => {
  const picked = Math.floor(Math.random() * 100);
  for (const [delay, texts] of JSON.parse(hint.dataset.loadingHint)) {
    setTimeout(() => { hint.textContent = texts[picked % texts.length]; }, delay);
  }
});
