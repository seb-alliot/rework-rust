// The moves of the staff, as the Svelte store makes them: a grade to another
// weight or pole, a pole to another place, a member to another grade. Used by
// `roles_tab.js` and `org_chart.js`; each throws when the bot refuses.
import { send } from 'kotbo/send';

/**
 * A weight between its neighbours, or all of them again (`moveRole`).
 * `grades`: every grade from the highest, `{id, level, pole}`, `pole` empty for none.
 * `target`: `{before, pole}`. `showing` runs before the writes. False when nothing moves.
 */
export async function moveGrade(server, grades, id, target, showing = () => {}) {
  if (id === target.before) return false;
  const moved = grades.find((grade) => grade.id === id);
  if (!moved) return false;
  const rest = grades.filter((grade) => grade !== moved);
  let at;
  if (target.before) {
    at = rest.findIndex((grade) => grade.id === target.before);
    if (at < 0) return false;
  } else {
    // Under the last of the pole; in an empty one, the grade keeps its weight.
    at = rest.findLastIndex((grade) => grade.pole === target.pole);
    if (at >= 0) at += 1;
  }
  const changesPole = moved.pole !== target.pole;
  const levels = new Map();
  let order = grades;
  if (at >= 0) {
    const above = rest[at - 1];
    const below = rest[at];
    const high = above ? above.level : below ? below.level + 20 : moved.level;
    const low = below ? below.level : Math.max(0, high - 20);
    order = [...rest.slice(0, at), moved, ...rest.slice(at)];
    if (high - low >= 2) levels.set(moved.id, Math.floor((high + low) / 2));
    else order.forEach((grade, index) => {
      const level = (order.length - index) * 10;
      if (level !== grade.level) levels.set(grade.id, level);
    });
    if (order.indexOf(moved) === grades.indexOf(moved) && !changesPole) return false;
  } else if (!changesPole) return false;

  showing();
  const pole = target.pole || null;
  const writes = [...levels].map(([grade, level]) => send('PATCH', `${server}/roles/${grade}`, grade === id && changesPole ? { level, hierarchyId: pole } : { level }));
  if (changesPole && !levels.has(id)) writes.push(send('PATCH', `${server}/roles/${id}`, { hierarchyId: pole }));
  await Promise.all(writes);
  // The order of equal weights follows the one shown.
  const ordered = order.map((grade) => ({ ...grade, level: levels.get(grade.id) ?? grade.level }));
  ordered.sort((left, right) => right.level - left.level);
  await send('PATCH', `${server}/roles/order`, { orderedRoleIds: ordered.map((grade) => grade.id) });
  return true;
}

const byOrder = (left, right) => left.sort - right.sort || left.name.localeCompare(right.name);

/** False if `parent` is the pole itself or one of its own. */
export function canAttach(poles, id, parent) {
  const seen = new Set();
  for (let cursor = parent; cursor && !seen.has(cursor);) {
    if (cursor === id) return false;
    seen.add(cursor);
    cursor = poles.find((pole) => pole.id === cursor)?.parent ?? null;
  }
  return true;
}

/** The poles under `parent`, in the order shown. */
export const siblingsOf = (poles, parent) => poles.filter((pole) => (pole.parent ?? null) === parent).sort(byOrder).map((pole) => pole.id);

/**
 * A pole under `parent`, before `before` or last (`moveHierarchy`).
 * `poles`: `{id, name, parent, sort}`. False when nothing moves.
 */
export async function moveHierarchy(server, poles, id, parent, before) {
  if (!poles.some((pole) => pole.id === id) || !canAttach(poles, id, parent)) return false;
  const order = siblingsOf(poles, parent).filter((sibling) => sibling !== id);
  const at = before ? order.indexOf(before) : -1;
  order.splice(at < 0 ? order.length : at, 0, id);
  const writes = [];
  order.forEach((siblingId, sortOrder) => {
    const sibling = poles.find((pole) => pole.id === siblingId);
    const change = {};
    if (sibling.sort !== sortOrder) change.sortOrder = sortOrder;
    if (siblingId === id && (sibling.parent ?? null) !== parent) change.parentHierarchyId = parent;
    if (Object.keys(change).length) writes.push(send('PATCH', `${server}/hierarchies/${siblingId}`, change));
  });
  if (!writes.length) return false;
  await Promise.all(writes);
  return true;
}

/**
 * A member to `grade` of `pole`, out of `from`, the pole they were shown in
 * (`moveMemberToGrade`): their grade changes, or the sync from Discord would
 * bring them back.
 */
export async function moveMember(server, userId, from, pole, grade) {
  const address = `${server}/members/${userId}/hierarchy-grade`;
  await send('PATCH', `${server}/members/${userId}`, { grade });
  await send('POST', address, { hierarchyId: pole, grade });
  if (from !== pole) await send('DELETE', `${address}/${from}`);
}
