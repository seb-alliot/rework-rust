// What the graph is drawn with.
const SVG = 'http://www.w3.org/2000/svg';
const STATUS_COLORS = { online: '#42b72a', idle: '#faa61a', dnd: '#f04747', offline: '#747f8d' };

export const statusColor = (status) => STATUS_COLORS[status] ?? STATUS_COLORS.offline;
export const initials = (label) => label.slice(0, 2).toUpperCase();

export function svg(name, attributes = {}, text) {
  const element = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  if (text !== undefined) element.textContent = text;
  return element;
}

export function html(name, className, text) {
  const element = document.createElement(name);
  if (className) element.className = className;
  if (text !== undefined) element.textContent = text;
  return element;
}

/** The portrait of a member, or its first letters. */
export function face(node, className) {
  const wrap = html('span', `igraph__face ${className}`);
  if (node?.avatar) {
    const image = html('img');
    image.crossOrigin = 'anonymous';
    image.alt = '';
    image.src = node.avatar;
    wrap.append(image);
  } else {
    const letters = html('span', '', initials(node?.label ?? ''));
    letters.setAttribute('aria-hidden', 'true');
    wrap.append(letters);
  }
  return wrap;
}
