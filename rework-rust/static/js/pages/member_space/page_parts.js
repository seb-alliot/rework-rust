// What the sections of the member's space share: its elements, its texts, and the line
// that tells what was saved. An answer that comes once the page is left writes on what
// is no longer shown.
export const LANGUAGE = document.documentElement.lang;

/** `page`: the `.me` of this visit. */
export function partsOf(page) {
  const one = (name, within = page) => within.querySelector(`[data-${name}]`);
  const copyOf = (name) => page.querySelector(`template[data-${name}]`).content.cloneNode(true).firstElementChild;
  let fading;

  function say(text, isError = false) {
    const line = one('notice');
    clearTimeout(fading);
    line.textContent = text;
    line.dataset.tone = isError ? 'error' : 'success';
    line.setAttribute('role', isError ? 'alert' : 'status');
    line.hidden = false;
    fading = setTimeout(() => { line.hidden = true; }, isError ? 7000 : 4000);
  }

  return { page, said: JSON.parse(page.dataset.said), one, copyOf, say };
}
