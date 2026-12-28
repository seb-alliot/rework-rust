// What the sections of the settings of the tower share.
export const written = (value) => value.toLocaleString(document.documentElement.lang);
export const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole);

/** Calls `show` now, and once `dependent_fields.js` followed each change of `form`. */
export function followed(form, show) {
  for (const type of ['input', 'change']) form.addEventListener(type, () => setTimeout(show));
  show();
}
