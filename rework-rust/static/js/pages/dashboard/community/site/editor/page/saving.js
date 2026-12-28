// The draft, saved by itself.
import { toast } from '../notices.js';
import { updateSitePage } from '../site_api.js';
import { siteErrorMessage } from '../texts.js';

export function addSaving(desk) {
  // ─── Saving ──────────────────────────────────────────────────────────────────

  desk.pending = {};
  let saveTimer = null;

  function queue(patch, delay = 900) {
    desk.pending = { ...desk.pending, ...patch };
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => flush(), delay);
  }

  async function flush() {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = null;
    if (!desk.page || Object.keys(desk.pending).length === 0) return true;
    const patch = desk.pending;
    desk.pending = {};
    desk.saving = true;
    desk.drawBar();
    try {
      const { page: saved } = await updateSitePage(desk.page.id, patch);
      desk.page = { ...desk.page, ...patch, slug: saved.slug, hasUnpublishedChanges: saved.hasUnpublishedChanges };
      desk.lastSavedAt = new Date();
      // The server may have cleaned the address.
      if (document.activeElement !== desk.slug) desk.slug.value = desk.page.slug;
      return true;
    } catch (problem) {
      desk.pending = { ...patch, ...desk.pending };
      toast.error(siteErrorMessage(problem));
      desk.agentBanner?.refresh();
      return false;
    } finally {
      desk.saving = false;
      desk.drawBar();
    }
  }

  // What is still to save goes when the page is left, by the browser or not.
  addEventListener('pagehide', () => flush(), { signal: desk.signal });
  desk.signal.addEventListener('abort', () => {
    flush();
    desk.siteEditor?.destroy();
  }, { once: true });

  function onDocChange(doc) {
    if (desk.page) desk.page.hasUnpublishedChanges = true;
    queue({ draftContent: doc }, 1500);
    desk.drawBar();
  }

  function setField(key, value) {
    if (!desk.page) return;
    desk.page[key] = value;
    queue({ [key]: value });
    desk.drawBar();
  }

  function commitTags() {
    setField('tags', desk.tags.value.split(',').map((tag) => tag.trim()).filter(Boolean).slice(0, 10));
  }

  function toggleRole(id) {
    if (!desk.page) return;
    setField('visibleRoleIds', desk.page.visibleRoleIds.includes(id) ? desk.page.visibleRoleIds.filter((role) => role !== id) : [...desk.page.visibleRoleIds, id]);
  }

  Object.assign(desk, { flush, onDocChange, setField, commitTags, toggleRole });
}
