// What differs between a card as the server holds it, `saved`, and as its fields show it,
// `draft`: by name, as the server takes it.
export function changesBetween(saved, draft) {
  const changes = {};
  const title = draft.title.trim();
  if (title && title !== saved.title) changes.title = title;
  const description = draft.description.trim() || null;
  if (description !== (saved.description ?? null)) changes.description = description;
  if ((draft.priority || null) !== (saved.priority ?? null)) changes.priority = draft.priority || null;
  if ((draft.dueDate || null) !== (saved.dueDate ?? null)) changes.dueDate = draft.dueDate || null;
  if (JSON.stringify(draft.labels) !== JSON.stringify(saved.labels)) changes.labels = draft.labels;
  if (JSON.stringify(draft.checklist) !== JSON.stringify(saved.checklist)) changes.checklist = draft.checklist;
  if (draft.type !== saved.type) changes.type = draft.type;
  const estimate = draft.estimate === null || draft.estimate === '' ? null : Math.max(0, Math.floor(Number(draft.estimate)));
  if (estimate !== (saved.estimate ?? null)) changes.estimate = estimate;
  if (draft.parentId !== (saved.parentId ?? '')) changes.parentId = draft.parentId || null;
  if (draft.columnId !== saved.columnId) changes.columnId = draft.columnId;
  if (draft.assigneeId !== (saved.assigneeId ?? '')) changes.assigneeId = draft.assigneeId || null;
  return changes;
}
