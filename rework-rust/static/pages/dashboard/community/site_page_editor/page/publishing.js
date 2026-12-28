// Publishing, planning, the preview, the history and the deletion.
import { openPage } from 'kotbo/show';
import { cloned } from '../dom.js';
import { confirmDialog, toast } from '../notices.js';
import {
  createSitePreviewLink,
  deleteSitePage,
  fetchSiteRevisions,
  publishSitePage,
  restoreSiteRevision,
  scheduleSitePage,
  unpublishSitePage,
} from '../site_api.js';
import { m, siteErrorMessage } from '../texts.js';

export function addPublishing(desk) {
  // ─── Publishing ──────────────────────────────────────────────────────────────

  async function publish() {
    if (!desk.page) return;
    desk.publishing = true;
    desk.drawBar();
    try {
      if (!(await desk.flush())) return;
      const { page: published } = await publishSitePage(desk.page.id);
      desk.page = { ...desk.page, publishedAt: published.publishedAt, firstPublishedAt: desk.page.firstPublishedAt ?? published.publishedAt, hasUnpublishedChanges: false, scheduledAt: null, publishedTitle: desk.page.title };
      toast.success(m.ste_published_toast());
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    } finally {
      desk.publishing = false;
      desk.drawBar();
    }
  }

  async function unpublish() {
    if (!desk.page) return;
    const ok = await confirmDialog.ask({ title: m.ste_unpublish_title(), description: m.ste_unpublish_confirm(), confirmLabel: m.ste_unpublish(), variant: 'danger' });
    if (!ok) return;
    try {
      await unpublishSitePage(desk.page.id);
      desk.page = { ...desk.page, publishedAt: null, hasUnpublishedChanges: true };
      desk.drawBar();
      toast.success(m.ste_unpublished_toast());
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    }
  }

  const scheduling = document.getElementById('spe-schedule');
  const scheduleAt = scheduling.querySelector('#spe-schedule-at');
  const scheduleConfirms = scheduling.querySelector('[data-schedule-confirms]');
  const unschedules = scheduling.querySelector('[data-unschedule]');

  async function schedule(at) {
    if (!desk.page) return;
    try {
      if (!(await desk.flush())) return;
      const { scheduledAt } = await scheduleSitePage(desk.page.id, at ? new Date(at).toISOString() : null);
      desk.page = { ...desk.page, scheduledAt };
      scheduling.close();
      desk.drawBar();
      toast.success(scheduledAt ? m.ste_scheduled_toast() : m.ste_unscheduled_toast());
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    }
  }

  async function preview() {
    if (!desk.page) return;
    // Opened at once (else blocked as a pop-up), filled afterwards.
    const tab = window.open('about:blank', '_blank');
    try {
      await desk.flush();
      const { url } = await createSitePreviewLink(desk.page.id);
      if (tab) {
        tab.opener = null;
        tab.location.href = url;
      }
      await navigator.clipboard?.writeText(url).catch(() => null);
      toast.info(m.ste_preview_copied());
    } catch (problem) {
      tab?.close();
      toast.error(siteErrorMessage(problem));
    }
  }

  const versions = document.getElementById('spe-history');

  function drawHistory(revisions) {
    versions.querySelector('[data-history-empty]').hidden = revisions.length > 0;
    const list = versions.querySelector('[data-history-list]');
    list.hidden = revisions.length === 0;
    list.replaceChildren(...revisions.map((revision, index) => {
      const row = cloned(versions.querySelector('[data-history-row]'));
      const said = [desk.when(revision.createdAt), revision.note, index === 0 && m.ste_history_current()];
      row.querySelector('.spe-revision__title').textContent = revision.title;
      row.querySelector('.spe-revision__said').textContent = said.filter(Boolean).join(' · ');
      row.querySelector('button').addEventListener('click', () => restore(revision));
      return row;
    }));
  }

  async function openHistory() {
    if (!desk.page) return;
    drawHistory([]);
    versions.showModal();
    try {
      drawHistory((await fetchSiteRevisions(desk.page.id)).revisions);
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    }
  }

  async function restore(revision) {
    if (!desk.page) return;
    const ok = await confirmDialog.ask({ title: m.ste_restore_title(), description: m.ste_restore_confirm(), confirmLabel: m.ste_restore() });
    if (!ok) return;
    try {
      await desk.flush();
      const { page: restored } = await restoreSiteRevision(desk.page.id, revision.id);
      versions.close();
      // Alone: the editor starts again from the restored draft. With several, the
      // server closed the room and the editor connects to it again by itself.
      if (desk.collabStatus === 'solo') desk.editor?.commands.setContent(restored.draftContent, { emitUpdate: false });
      desk.page = { ...desk.page, title: restored.title, hasUnpublishedChanges: true };
      desk.title.value = desk.page.title;
      desk.drawBar();
      toast.success(m.ste_restored_toast());
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    }
  }

  async function remove() {
    if (!desk.page) return;
    const ok = await confirmDialog.ask({ title: m.ste_delete_page_title(), description: m.ste_delete_page_confirm({ title: desk.page.title }), confirmLabel: m.common_delete(), variant: 'danger' });
    if (!ok) return;
    try {
      await deleteSitePage(desk.page.id);
      desk.pending = {};
      openPage(desk.kindRoot());
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    }
  }

  Object.assign(desk, {
    publish, unpublish, scheduling, scheduleAt, scheduleConfirms, unschedules, schedule,
    preview, openHistory, remove,
  });
}
