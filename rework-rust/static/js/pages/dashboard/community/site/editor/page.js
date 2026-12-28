// Editing a page of the site (free page, wiki page, blog article), as
// `SitePageEditor.svelte`.
//
// The title is typed at the top, the content in the WYSIWYG canvas, the
// settings (address, visibility, tags, cover, search engines) in the side
// panel. The draft saves itself; `Publish` puts it online and makes a version
// in the history, which one can come back to.
import { onPage } from 'kotbo/page';
import { openPage } from 'kotbo/show';
import { siteIconSvg } from 'kotbo/site';
import { setupAddPanel } from './add_panel.js';
import { followAgent } from './agent_lock.js';
import { openAssetPicker } from './asset_picker.js';
import { check, h } from './dom.js';
import { confirmDialog, toast } from './notices.js';
import { insertSection } from './section_commands.js';
import { setupSectionInspector } from './section_inspector.js';
import {
  createSitePreviewLink, deleteSitePage, fetchSiteCatalog, fetchSitePage, fetchSiteRevisions, fetchSiteState, publishSitePage,
  restoreSiteRevision, scheduleSitePage, unpublishSitePage, updateSitePage,
} from './site_api.js';
import { createSiteEditor } from './site_editor.js';
import { collaboratorColor } from './site_nodes.js';
import { dateLocale, m, siteErrorMessage } from './texts.js';

onPage('[data-editor]', (root, signal) => {
  const { guildId, pageId } = root.dataset;
  const one = (selector) => root.querySelector(selector);
  const shown = one('[data-shown]');

  for (const holder of document.querySelectorAll('[data-site-icon]')) {
    holder.insertAdjacentHTML('afterbegin', siteIconSvg(holder.dataset.siteIcon, Number(holder.dataset.size ?? 18)));
  }

  let siteState = null;
  let page = null;
  let catalog = null;
  let editor = null;
  let siteEditor = null;
  let addPanel = null;
  let inspector = null;
  let agentBanner = null;

  let collabStatus = 'connecting';
  let peers = [];
  let saving = false;
  let lastSavedAt = null;
  // Full screen, as a site builder: adding on the left, settings on the right.
  // On a narrow screen, both panels become drawers, one at a time.
  let addOpen = true;
  let rightOpen = true;
  let rightTab = 'section';
  let device = 'desktop';
  let activeSection = null;
  let narrow = false;
  let publishing = false;
  let agentLocked = false;

  const me = { name: root.dataset.memberName || 'Kotbo', color: collaboratorColor(root.dataset.memberId || 'x') };
  const when = (instant) => new Date(instant).toLocaleString(dateLocale(), { dateStyle: 'medium', timeStyle: 'short' });

  const kindRoot = () => (page?.kind === 'WIKI' ? root.dataset.backWiki : page?.kind === 'BLOG' ? root.dataset.backBlog : root.dataset.backPage);

  function publicUrl() {
    if (!siteState?.site || !page) return null;
    const base = `${siteState.baseUrl}${siteState.site.slug}`;
    if (page.id === siteState.site.homePageId) return base;
    return page.kind === 'WIKI' ? `${base}/wiki/${page.slug}` : page.kind === 'BLOG' ? `${base}/blog/${page.slug}` : `${base}/${page.slug}`;
  }

  function status() {
    if (page.scheduledAt) return { label: m.ste_status_scheduled({ date: when(page.scheduledAt) }), tone: 'info' };
    if (!page.publishedAt) return { label: m.ste_status_draft(), tone: 'muted' };
    if (page.hasUnpublishedChanges) return { label: m.ste_status_changes(), tone: 'warning' };
    return { label: m.ste_status_published(), tone: 'ok' };
  }

  // ─── What the bar and the panels show ────────────────────────────────────────

  const title = one('[data-title]');
  const publishes = one('[data-publish]');
  const left = one('[data-left]');
  const right = one('[data-right]');
  const slug = one('#spe-slug');
  const visibility = one('#spe-visibility');
  const parent = one('#spe-parent');
  const excerpt = one('#spe-excerpt');
  const tags = one('#spe-tags');
  const pageIcon = one('#spe-icon');
  const comments = one('[data-comments] input');
  const seoTitle = one('#spe-seo-title');
  const seoDescription = one('#spe-seo-description');

  function drawBar() {
    // A save may end once the page is left: the title is the next one's.
    if (signal.aborted) return;
    const { label, tone } = status();
    const pill = one('[data-status]');
    pill.textContent = label;
    pill.className = `spe-pill spe-pill-${tone}`;
    one('[data-save]').textContent = saving ? m.ste_saving() : collabStatus === 'connected' ? m.ste_saved_live() : lastSavedAt ? m.ste_saved_at({ time: lastSavedAt.toLocaleTimeString(dateLocale(), { timeStyle: 'short' }) }) : '';
    one('[data-offline]').hidden = collabStatus !== 'disconnected';
    title.readOnly = agentLocked;
    one('[data-back]').href = kindRoot();

    const address = publicUrl();
    const view = one('[data-view]');
    view.hidden = !(address && page.publishedAt);
    if (address) view.href = address;

    const nothingNew = Boolean(page.publishedAt) && !page.hasUnpublishedChanges;
    publishes.disabled = publishing || agentLocked || nothingNew;
    publishes.title = agentLocked ? m.ste_reason_agent_locked() : nothingNew ? m.ste_reason_nothing_to_publish() : '';
    one('[data-publish-label]').textContent = page.publishedAt ? m.ste_publish_changes() : m.ste_publish();

    one('#spe-slug-help').textContent = address ?? '';
    one('[data-unpublish]').hidden = !page.publishedAt;
    document.title = `${page.title || m.ste_editor_title()} · Kotbo`;
  }

  function drawPeers() {
    const list = one('[data-peers]');
    list.hidden = peers.length === 0;
    list.replaceChildren(
      ...peers.slice(0, 5).map((peer) => h('li', { title: peer.name, style: { '--peer': peer.color } }, peer.name.slice(0, 1).toUpperCase())),
      ...(peers.length > 5 ? [h('li', { class: 'spe-peers-more' }, `+${peers.length - 5}`)] : []),
    );
  }

  function drawPanels() {
    left.hidden = !addOpen;
    right.hidden = !rightOpen;
    left.inert = right.inert = agentLocked;
    for (const tab of root.querySelectorAll('[data-right-tab]')) {
      const isPicked = tab.dataset.rightTab === rightTab;
      tab.setAttribute('aria-selected', String(isPicked));
      tab.tabIndex = isPicked ? 0 : -1;
    }
    one('[data-section-panel]').hidden = rightTab !== 'section';
    one('[data-page-panel]').hidden = rightTab !== 'page';
    const pressed = { add: addOpen, section: rightOpen && rightTab === 'section', page: rightOpen && rightTab === 'page' };
    for (const each of root.querySelectorAll('[data-dock]')) each.setAttribute('aria-pressed', String(pressed[each.dataset.dock]));
    for (const each of root.querySelectorAll('[data-device]')) each.setAttribute('aria-pressed', String(each.dataset.device === device));
    if (addOpen && siteEditor && editor) addPanel?.show(siteEditor.elementItems());
  }

  function drawRoles() {
    one('[data-roles]').hidden = page.visibility !== 'ROLES';
    one('[data-roles-list]').replaceChildren(...(catalog?.roles ?? []).map((role) => {
      const name = h('span', { style: { color: role.color === '#000000' ? 'inherit' : role.color } }, `@${role.name}`);
      return check(name, page.visibleRoleIds.includes(role.id), () => toggleRole(role.id));
    }));
  }

  function drawCover() {
    const image = one('[data-cover-image]');
    image.hidden = !page.coverUrl;
    if (page.coverUrl) image.src = page.coverUrl;
    one('[data-cover-set]').hidden = !page.coverUrl;
    one('[data-cover-unset]').hidden = Boolean(page.coverUrl);
  }

  /** The settings of the page, written once it is read. */
  function fillPage() {
    title.value = page.title;
    slug.value = page.slug;
    visibility.value = page.visibility;
    one('[data-parent]').hidden = page.kind !== 'WIKI';
    const wikiParents = (siteState?.pages ?? []).filter((each) => each.kind === 'WIKI' && each.id !== page.id);
    parent.append(...wikiParents.map((each) => h('option', { value: each.id }, each.title)));
    parent.value = page.parentId ?? '';
    excerpt.value = page.excerpt ?? '';
    one('#spe-excerpt-help').textContent = page.kind === 'BLOG' ? m.ste_excerpt_hint_blog() : m.ste_excerpt_hint();
    one('[data-tags]').hidden = page.kind === 'PAGE';
    tags.value = page.tags.join(', ');
    pageIcon.value = page.icon ?? '';
    one('[data-comments]').hidden = page.kind !== 'BLOG';
    comments.checked = page.commentsEnabled;
    seoTitle.value = page.seoTitle ?? '';
    seoDescription.value = page.seoDescription ?? '';
    one('[data-module-off]').hidden = siteState.modules.site;
    drawRoles();
    drawCover();
  }

  // ─── Saving ──────────────────────────────────────────────────────────────────

  let pending = {};
  let saveTimer = null;

  function queue(patch, delay = 900) {
    pending = { ...pending, ...patch };
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => flush(), delay);
  }

  async function flush() {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = null;
    if (!page || Object.keys(pending).length === 0) return true;
    const patch = pending;
    pending = {};
    saving = true;
    drawBar();
    try {
      const { page: saved } = await updateSitePage(page.id, patch);
      page = { ...page, ...patch, slug: saved.slug, hasUnpublishedChanges: saved.hasUnpublishedChanges };
      lastSavedAt = new Date();
      // The server may have cleaned the address.
      if (document.activeElement !== slug) slug.value = page.slug;
      return true;
    } catch (problem) {
      pending = { ...patch, ...pending };
      toast.error(siteErrorMessage(problem));
      agentBanner?.refresh();
      return false;
    } finally {
      saving = false;
      drawBar();
    }
  }

  // What is still to save goes when the page is left, by the browser or not.
  addEventListener('pagehide', () => flush(), { signal });
  signal.addEventListener('abort', () => {
    flush();
    siteEditor?.destroy();
  }, { once: true });

  function onDocChange(doc) {
    if (page) page.hasUnpublishedChanges = true;
    queue({ draftContent: doc }, 1500);
    drawBar();
  }

  function setField(key, value) {
    if (!page) return;
    page[key] = value;
    queue({ [key]: value });
    drawBar();
  }

  function commitTags() {
    setField('tags', tags.value.split(',').map((tag) => tag.trim()).filter(Boolean).slice(0, 10));
  }

  function toggleRole(id) {
    if (!page) return;
    setField('visibleRoleIds', page.visibleRoleIds.includes(id) ? page.visibleRoleIds.filter((role) => role !== id) : [...page.visibleRoleIds, id]);
  }

  // ─── Publishing ──────────────────────────────────────────────────────────────

  async function publish() {
    if (!page) return;
    publishing = true;
    drawBar();
    try {
      if (!(await flush())) return;
      const { page: published } = await publishSitePage(page.id);
      page = { ...page, publishedAt: published.publishedAt, firstPublishedAt: page.firstPublishedAt ?? published.publishedAt, hasUnpublishedChanges: false, scheduledAt: null, publishedTitle: page.title };
      toast.success(m.ste_published_toast());
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    } finally {
      publishing = false;
      drawBar();
    }
  }

  async function unpublish() {
    if (!page) return;
    const ok = await confirmDialog.ask({ title: m.ste_unpublish_title(), description: m.ste_unpublish_confirm(), confirmLabel: m.ste_unpublish(), variant: 'danger' });
    if (!ok) return;
    try {
      await unpublishSitePage(page.id);
      page = { ...page, publishedAt: null, hasUnpublishedChanges: true };
      drawBar();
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
    if (!page) return;
    try {
      if (!(await flush())) return;
      const { scheduledAt } = await scheduleSitePage(page.id, at ? new Date(at).toISOString() : null);
      page = { ...page, scheduledAt };
      scheduling.close();
      drawBar();
      toast.success(scheduledAt ? m.ste_scheduled_toast() : m.ste_unscheduled_toast());
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    }
  }

  async function preview() {
    if (!page) return;
    // Opened at once (else blocked as a pop-up), filled afterwards.
    const tab = window.open('about:blank', '_blank');
    try {
      await flush();
      const { url } = await createSitePreviewLink(page.id);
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
    list.replaceChildren(...revisions.map((revision, index) => h('li', {},
      h('div', { class: 'spe-revision' },
        h('p', { class: 'spe-revision__title' }, revision.title),
        h('p', { class: 'spe-revision__said' }, `${when(revision.createdAt)}${revision.note ? ` · ${revision.note}` : ''}${index === 0 ? ` · ${m.ste_history_current()}` : ''}`)),
      h('button', { class: 'btn btn-ghost btn-sm', type: 'button', onclick: () => restore(revision) }, m.ste_restore()))));
  }

  async function openHistory() {
    if (!page) return;
    drawHistory([]);
    versions.showModal();
    try {
      drawHistory((await fetchSiteRevisions(page.id)).revisions);
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    }
  }

  async function restore(revision) {
    if (!page) return;
    const ok = await confirmDialog.ask({ title: m.ste_restore_title(), description: m.ste_restore_confirm(), confirmLabel: m.ste_restore() });
    if (!ok) return;
    try {
      await flush();
      const { page: restored } = await restoreSiteRevision(page.id, revision.id);
      versions.close();
      // Alone: the editor starts again from the restored draft. With several, the
      // server closed the room and the editor connects to it again by itself.
      if (collabStatus === 'solo') editor?.commands.setContent(restored.draftContent, { emitUpdate: false });
      page = { ...page, title: restored.title, hasUnpublishedChanges: true };
      title.value = page.title;
      drawBar();
      toast.success(m.ste_restored_toast());
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    }
  }

  async function remove() {
    if (!page) return;
    const ok = await confirmDialog.ask({ title: m.ste_delete_page_title(), description: m.ste_delete_page_confirm({ title: page.title }), confirmLabel: m.common_delete(), variant: 'danger' });
    if (!ok) return;
    try {
      await deleteSitePage(page.id);
      pending = {};
      openPage(kindRoot());
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    }
  }

  // ─── Panels ──────────────────────────────────────────────────────────────────

  function togglePanel(which, tab) {
    if (which === 'add') {
      addOpen = !addOpen;
      if (narrow && addOpen) rightOpen = false;
    } else {
      rightOpen = tab && tab !== rightTab ? true : !rightOpen;
      if (tab) rightTab = tab;
      if (narrow && rightOpen) addOpen = false;
    }
    drawPanels();
  }

  function addSection(preset) {
    if (!editor) return;
    const name = siteState?.site?.name ?? '';
    insertSection(editor, preset.build({ siteName: name || siteState?.guild?.name || m.ste_default_server_name() }), activeSection?.pos ?? null);
    if (narrow) addOpen = false;
    // A section with an image background opens on its settings, to choose the image.
    if (preset.id === 'hero-image') {
      rightTab = 'section';
      rightOpen = true;
    }
    drawPanels();
  }

  function addElement(item) {
    siteEditor?.runElement(item);
    if (narrow) addOpen = false;
    drawPanels();
  }

  function openSectionSettings() {
    rightTab = 'section';
    rightOpen = true;
    if (narrow) addOpen = false;
    drawPanels();
  }

  function pickCover() {
    openAssetPicker({
      mayDelete: siteState.rights.manage,
      picked: (asset) => {
        setField('coverUrl', asset.url);
        drawCover();
      },
    });
  }

  function listen() {
    title.addEventListener('input', () => setField('title', title.value));
    slug.addEventListener('change', () => setField('slug', slug.value));
    visibility.addEventListener('change', () => {
      setField('visibility', visibility.value);
      drawRoles();
    });
    parent.addEventListener('change', () => setField('parentId', parent.value || null));
    excerpt.addEventListener('input', () => setField('excerpt', excerpt.value));
    tags.addEventListener('change', commitTags);
    pageIcon.addEventListener('change', () => setField('icon', pageIcon.value || null));
    comments.addEventListener('change', () => setField('commentsEnabled', comments.checked));
    seoTitle.addEventListener('input', () => setField('seoTitle', seoTitle.value || null));
    seoDescription.addEventListener('input', () => setField('seoDescription', seoDescription.value || null));
    for (const picks of root.querySelectorAll('[data-cover-picks]')) picks.addEventListener('click', pickCover);
    one('[data-cover-removes]').addEventListener('click', () => {
      setField('coverUrl', null);
      drawCover();
    });

    one('[data-history]').addEventListener('click', openHistory);
    one('[data-preview]').addEventListener('click', preview);
    publishes.addEventListener('click', publish);
    one('[data-unpublish]').addEventListener('click', unpublish);
    one('[data-delete]').addEventListener('click', remove);
    one('[data-schedule]').addEventListener('click', () => {
      scheduleAt.min = new Date(Date.now() + 5 * 60_000).toISOString().slice(0, 16);
      unschedules.hidden = !page.scheduledAt;
      scheduling.showModal();
    });
    scheduleAt.addEventListener('input', () => (scheduleConfirms.disabled = !scheduleAt.value));
    scheduleConfirms.addEventListener('click', () => schedule(scheduleAt.value));
    unschedules.addEventListener('click', () => schedule(null));

    one('[data-left-closes]').addEventListener('click', () => {
      addOpen = false;
      drawPanels();
    });
    one('[data-right-closes]').addEventListener('click', () => {
      rightOpen = false;
      drawPanels();
    });
    for (const tab of root.querySelectorAll('[data-right-tab]')) {
      tab.addEventListener('click', () => {
        rightTab = tab.dataset.rightTab;
        drawPanels();
      });
    }
    for (const each of root.querySelectorAll('[data-dock]')) {
      each.addEventListener('click', () => (each.dataset.dock === 'add' ? togglePanel('add') : togglePanel('right', each.dataset.dock)));
    }
    for (const each of root.querySelectorAll('[data-device]')) {
      each.addEventListener('click', () => {
        device = each.dataset.device;
        siteEditor?.setDevice(device);
        drawPanels();
      });
    }

    const query = window.matchMedia('(max-width: 900px)');
    const sync = () => {
      narrow = query.matches;
      // On a phone, the drawers start closed: the page first.
      if (narrow) addOpen = rightOpen = false;
      drawPanels();
    };
    sync();
    query.addEventListener('change', sync, { signal });
  }

  // ─── Reading the page, then starting the editor ──────────────────────────────

  async function load() {
    try {
      const [state, read, blocks] = await Promise.all([fetchSiteState(), fetchSitePage(pageId), fetchSiteCatalog()]);
      siteState = state;
      page = read.page;
      catalog = blocks;
    } catch {
      one('[data-loading]').hidden = true;
      one('[data-failed]').hidden = false;
      return;
    }
    if (signal.aborted) return;
    one('[data-loading]').hidden = true;
    shown.hidden = false;
    fillPage();
    drawBar();
    listen();

    addPanel = setupAddPanel({ catalog, onAddSection: addSection, onAddElement: addElement });
    inspector = setupSectionInspector({ editor: () => editor, canManageAssets: siteState.rights.manage });
    siteEditor = createSiteEditor({
      guildId,
      pageId: page.id,
      initialContent: page.draftContent,
      wide: page.kind === 'PAGE',
      user: me,
      catalog,
      pages: siteState.pages,
      theme: siteState.site?.theme ?? 'verre',
      themeSettings: siteState.site?.themeSettings ?? {},
      canManageAssets: siteState.rights.manage,
      onEditor: (made) => {
        editor = made;
        drawPanels();
      },
      onActiveSection: (section) => {
        activeSection = section;
        inspector.show(editor ? section : null);
      },
      onChange: onDocChange,
      onStatus: (next) => {
        collabStatus = next;
        drawBar();
      },
      onPeers: (list) => {
        peers = list;
        drawPeers();
      },
      onSectionSettings: openSectionSettings,
    });
    agentBanner = followAgent({
      siteId: siteState.site?.id ?? null,
      canManage: siteState.rights.manage,
      signal,
      onChange: (locked) => {
        if (locked === agentLocked) return;
        agentLocked = locked;
        siteEditor.setReadOnly(locked);
        drawBar();
        drawPanels();
      },
    });
  }

  load();
});
