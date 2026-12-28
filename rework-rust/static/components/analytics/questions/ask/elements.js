// What the search and the report are drawn with.

/** `<tag class="…">` holding `children`, texts or elements. */
export function el(tag, className, ...children) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  element.append(...children.filter((child) => child !== null && child !== undefined && child !== ''));
  return element;
}
