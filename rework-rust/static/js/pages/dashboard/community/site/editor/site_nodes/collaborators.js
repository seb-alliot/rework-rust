// The colors of those who write together.

export const COLLABORATOR_HUES = 12;
export function collaboratorColor(id) {
  let hash = 0;
  for (const ch of id)
    hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
  return `hsl(${(hash % COLLABORATOR_HUES) * (360 / COLLABORATOR_HUES)} 70% 55%)`;
}
export function collaboratorSelection(user) {
  const hue = Number(/^hsl\((\d+) /.exec(user.color ?? '')?.[1]);
  const step = 360 / COLLABORATOR_HUES;
  const index = Number.isInteger(hue / step) && hue < 360 ? hue / step : null;
  return { class: index === null ? 'collab-selection' : `collab-selection collab-hue-${index}` };
}
