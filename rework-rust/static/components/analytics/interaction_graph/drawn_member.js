// A member of the graph: an avatar ringed by its presence, its name under it.
import { initials, statusColor, svg } from './elements.js';

export function drawMember(node) {
  const group = svg('g', { transform: `translate(${node.x}, ${node.y})`, class: 'igraph__node' });
  const halo = svg('circle', {
    r: node.radius + 5, fill: 'none', stroke: '#1877f2', 'stroke-width': 2.5, 'stroke-opacity': 0.85, class: 'igraph__halo',
  });
  group.append(halo, svg('circle', {
    r: node.radius, fill: '#18191a', stroke: statusColor(node.status), 'stroke-width': node.isHub ? 3 : 2,
  }));
  const inner = node.radius - 1.5;
  if (node.avatar) {
    group.append(svg('image', {
      href: node.avatar, x: -inner, y: -inner, width: inner * 2, height: inner * 2,
      'clip-path': 'url(#igraph-clip)', preserveAspectRatio: 'xMidYMid slice', crossorigin: 'anonymous',
    }));
  } else {
    group.append(
      svg('circle', { r: inner, fill: node.isHub ? 'url(#igraph-hub)' : 'url(#igraph-node)' }),
      svg('text', {
        'text-anchor': 'middle', dy: '0.3em', fill: '#f1f5f9', 'font-size': node.radius * 0.55, 'font-weight': 'bold', class: 'igraph__letters',
      }, initials(node.label)),
    );
  }
  group.append(svg('circle', {
    cx: node.radius * 0.7, cy: node.radius * 0.7, r: Math.max(4, node.radius * 0.2),
    fill: statusColor(node.status), stroke: '#18191a', 'stroke-width': 1.8,
  }));
  const fontSize = Math.max(8.5, node.radius * 0.42);
  const textWidth = Math.max(32, node.label.length * fontSize * 0.58);
  const label = svg('g', { transform: `translate(0, ${node.radius + fontSize + 4})`, class: 'igraph__label' });
  const pill = svg('rect', {
    x: -textWidth / 2 - 4, y: -fontSize / 2 - 3, width: textWidth + 8, height: fontSize + 6, rx: 4,
    fill: '#18191a', 'fill-opacity': 0.9, 'stroke-width': 0.8,
  });
  const name = svg('text', { 'text-anchor': 'middle', dy: '0.35em', 'font-size': fontSize, class: 'igraph__label-text' }, node.label);
  label.append(pill, name);
  group.append(label);
  return { node, group, halo, label, pill, name };
}
