// The figures of the member picked, and the five it talks the most with.
import { face, html, initials, statusColor } from './elements.js';

/** `focus(id)` picks another one. */
export function profileIn(root, { edges, byId, adjacency, focus }) {
  const summary = root.querySelector('[data-graph-summary]');
  const profile = root.querySelector('[data-graph-profile]');

  function statsOf(id) {
    const stats = { mention: 0, reply: 0, reaction: 0, total: 0 };
    for (const edge of edges) {
      if ((edge.from === id || edge.to === id) && edge.kind in stats) {
        stats[edge.kind] += edge.count;
        stats.total += edge.count;
      }
    }
    return stats;
  }

  /** Shows the member `selected`, or the summary without one. */
  function show(selected) {
    const node = selected ? byId.get(selected) : null;
    summary.hidden = Boolean(node);
    profile.hidden = !node;
    if (!node) return;
    const stats = statsOf(node.id);
    const avatar = profile.querySelector('[data-graph-avatar]');
    const letters = profile.querySelector('[data-graph-initials]');
    avatar.hidden = !node.avatar;
    letters.hidden = Boolean(node.avatar);
    if (node.avatar) avatar.src = node.avatar;
    letters.textContent = initials(node.label);
    for (const dot of profile.querySelectorAll('[data-graph-status-dot]')) dot.style.background = statusColor(node.status);
    profile.querySelector('[data-graph-name]').textContent = node.label;
    profile.querySelector('[data-graph-hub]').hidden = !node.isHub;
    profile.querySelector('[data-graph-status]').textContent = node.status_label;
    for (const count of profile.querySelectorAll('[data-graph-count]')) count.textContent = stats[count.dataset.graphCount];
    const file = profile.querySelector('[data-graph-file]');
    file.hidden = !node.file;
    if (node.file) file.href = node.file;

    const closest = [...(adjacency.get(node.id) ?? [])]
      .map(([id, count]) => ({ other: byId.get(id), id, count }))
      .sort((a, b) => b.count - a.count)
      .slice(0, 5);
    profile.querySelector('[data-graph-nobody]').hidden = closest.length > 0;
    profile.querySelector('[data-graph-interlocutors]').replaceChildren(...closest.map(({ other, id, count }) => {
      const button = html('button', 'igraph__interlocutor');
      button.type = 'button';
      const row = html('span', 'igraph__interlocutor-row');
      const portrait = face(other, 'igraph__face--sm');
      const dot = html('span', 'igraph__dot');
      dot.style.background = statusColor(other?.status);
      portrait.append(dot);
      const text = html('span', 'igraph__interlocutor-text');
      text.append(
        html('span', 'igraph__interlocutor-name', other?.label ?? root.dataset.fallback),
        html('span', 'igraph__interlocutor-count', root.dataset.countText.replace('{count}', count)),
      );
      row.append(portrait, text);
      const track = html('span', 'igraph__share');
      const fill = html('span');
      fill.style.width = `${Math.min(100, (count / stats.total) * 100)}%`;
      track.append(fill);
      button.append(row, track);
      button.addEventListener('click', () => focus(id));
      return button;
    }));
  }

  return show;
}
