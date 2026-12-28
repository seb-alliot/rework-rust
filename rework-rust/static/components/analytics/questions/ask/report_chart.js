// The curve of a report.
import { labeled } from 'kotbo/labeled';
import { el } from './elements.js';
import { curvesOf } from '../share.js';

/** The curve of a report, over the one before when it is compared. */
export function chartOf(chart, isCompared, t) {
  const { width, height, now, before } = curvesOf(chart, isCompared);
  const written = (points) => points.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(' ');
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', `0 0 ${width} ${height}`);
  svg.setAttribute('role', 'img');
  svg.setAttribute('aria-label', labeled(chart.label, `${chart.format(Math.min(...chart.values))} – ${chart.format(Math.max(...chart.values))}`));
  const line = (points, attributes) => {
    const drawn = document.createElementNS('http://www.w3.org/2000/svg', 'polyline');
    for (const [name, value] of Object.entries({ points: written(points), fill: 'none', 'stroke-linejoin': 'round', ...attributes })) drawn.setAttribute(name, value);
    return drawn;
  };
  if (isCompared) svg.append(line(before, { stroke: 'var(--on-surface-variant)', 'stroke-width': 2, 'stroke-dasharray': '6 5' }));
  svg.append(line(now, { stroke: 'var(--series-1)', 'stroke-width': 3, 'stroke-linecap': 'round' }));
  const caption = isCompared && el('figcaption', '', el('span', '', el('i', 'ask-report__series'), chart.label), el('span', '', el('i', ''), t('anx_ask_before')));
  return el('figure', 'trend-chart', svg, caption || null);
}
