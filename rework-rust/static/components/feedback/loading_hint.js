// `components/feedback/loading_hint.html`: its texts, one by one, until what is awaited
// takes its place.
for (const hint of document.querySelectorAll('[data-loading-hint]')) {
  const picked = Math.floor(Math.random() * 100);
  for (const [delay, texts] of JSON.parse(hint.dataset.loadingHint)) {
    setTimeout(() => { hint.textContent = texts[picked % texts.length]; }, delay);
  }
}
