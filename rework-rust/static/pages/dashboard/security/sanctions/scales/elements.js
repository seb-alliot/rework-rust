// The elements the editor is made of.
export const made = (tag, props = {}, ...children) => {
  const element = Object.assign(document.createElement(tag), props);
  element.append(...children.filter((child) => child !== null && child !== undefined));
  return element;
};
const sprite = document.querySelector('svg.icon use')?.getAttribute('href')?.split('#')[0] ?? '';
export const icon = (name, size = 14) => {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('class', 'icon');
  svg.setAttribute('width', size);
  svg.setAttribute('height', size);
  svg.setAttribute('aria-hidden', 'true');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', `${sprite}#${name}`);
  svg.append(use);
  return svg;
};
export const button = (props, ...children) => made('button', { type: 'button', ...props }, ...children);
// The editor's fields are never sent themselves: the list is.
export const field = (tag, props) => {
  const element = made(tag, props);
  element.dataset.unsent = '';
  return element;
};
