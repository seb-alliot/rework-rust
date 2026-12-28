// Editing a page of the site (free page, wiki page, blog article), as
// `SitePageEditor.svelte`.
//
// The title is typed at the top, the content in the WYSIWYG canvas, the
// settings (address, visibility, tags, cover, search engines) in the side
// panel. The draft saves itself; `Publish` puts it online and makes a version
// in the history, which one can come back to.
import { onPage } from 'kotbo/page';
import { siteIconSvg } from 'kotbo/site';
import { setupAddPanel } from './add_panel.js';
import { followAgent } from './agent_lock.js';
import { setupSectionInspector } from './section_inspector.js';
import { fetchSiteCatalog, fetchSitePage, fetchSiteState } from './site_api.js';
import { createSiteEditor } from './site_editor.js';
import { collaboratorColor } from './site_nodes.js';
import { dateLocale, m } from './texts.js';
import { addDrawing } from './page/bar_and_panels.js';
import { addSaving } from './page/saving.js';
import { addPublishing } from './page/publishing.js';
import { addPanels } from './page/panels.js';

onPage('[data-editor]', (root, signal) => {
  // What the modules of `page/` share: the page, the panels, and what each can do.
  const desk = {};

  const { guildId, pageId } = root.dataset;
  const one = (selector) => root.querySelector(selector);
  const shown = one('[data-shown]');

  for (const holder of document.querySelectorAll('[data-site-icon]')) {
    holder.insertAdjacentHTML('afterbegin', siteIconSvg(holder.dataset.siteIcon, Number(holder.dataset.size ?? 18)));
  }

  desk.siteState = null;
  desk.page = null;
  desk.catalog = null;
  desk.editor = null;
  desk.siteEditor = null;
  desk.addPanel = null;
  let inspector = null;
  desk.agentBanner = null;

  desk.collabStatus = 'connecting';
  desk.peers = [];
  desk.saving = false;
  desk.lastSavedAt = null;
  // Full screen, as a site builder: adding on the left, settings on the right.
  // On a narrow screen, both panels become drawers, one at a time.
  desk.addOpen = true;
  desk.rightOpen = true;
  desk.rightTab = 'section';
  desk.device = 'desktop';
  desk.activeSection = null;
  desk.narrow = false;
  desk.publishing = false;
  desk.agentLocked = false;

  const me = { name: root.dataset.memberName || 'Kotbo', color: collaboratorColor(root.dataset.memberId || 'x') };
  const when = (instant) => new Date(instant).toLocaleString(dateLocale(), { dateStyle: 'medium', timeStyle: 'short' });

  const kindRoot = () => (desk.page?.kind === 'WIKI' ? root.dataset.backWiki : desk.page?.kind === 'BLOG' ? root.dataset.backBlog : root.dataset.backPage);

  function publicUrl() {
    if (!desk.siteState?.site || !desk.page) return null;
    const base = `${desk.siteState.baseUrl}${desk.siteState.site.slug}`;
    if (desk.page.id === desk.siteState.site.homePageId) return base;
    return desk.page.kind === 'WIKI' ? `${base}/wiki/${desk.page.slug}` : desk.page.kind === 'BLOG' ? `${base}/blog/${desk.page.slug}` : `${base}/${desk.page.slug}`;
  }

  function status() {
    if (desk.page.scheduledAt) return { label: m.ste_status_scheduled({ date: when(desk.page.scheduledAt) }), tone: 'info' };
    if (!desk.page.publishedAt) return { label: m.ste_status_draft(), tone: 'muted' };
    if (desk.page.hasUnpublishedChanges) return { label: m.ste_status_changes(), tone: 'warning' };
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

  Object.assign(desk, {
    root, signal, one, when, kindRoot, publicUrl, status, title, publishes, left, right,
    slug, visibility, parent, excerpt, tags, pageIcon, comments, seoTitle, seoDescription,
  });
  addDrawing(desk);
  addSaving(desk);
  addPublishing(desk);
  addPanels(desk);

  // ─── Reading the page, then starting the editor ──────────────────────────────

  async function load() {
    try {
      const [state, read, blocks] = await Promise.all([fetchSiteState(), fetchSitePage(pageId), fetchSiteCatalog()]);
      desk.siteState = state;
      desk.page = read.page;
      desk.catalog = blocks;
    } catch {
      one('[data-loading]').hidden = true;
      one('[data-failed]').hidden = false;
      return;
    }
    if (signal.aborted) return;
    one('[data-loading]').hidden = true;
    shown.hidden = false;
    desk.fillPage();
    desk.drawBar();
    desk.listen();

    desk.addPanel = setupAddPanel({ catalog: desk.catalog, onAddSection: desk.addSection, onAddElement: desk.addElement });
    inspector = setupSectionInspector({ editor: () => desk.editor, canManageAssets: desk.siteState.rights.manage });
    desk.siteEditor = createSiteEditor({
      guildId,
      pageId: desk.page.id,
      initialContent: desk.page.draftContent,
      wide: desk.page.kind === 'PAGE',
      user: me,
      catalog: desk.catalog,
      pages: desk.siteState.pages,
      theme: desk.siteState.site?.theme ?? 'verre',
      themeSettings: desk.siteState.site?.themeSettings ?? {},
      canManageAssets: desk.siteState.rights.manage,
      onEditor: (made) => {
        desk.editor = made;
        desk.drawPanels();
      },
      onActiveSection: (section) => {
        desk.activeSection = section;
        inspector.show(desk.editor ? section : null);
      },
      onChange: desk.onDocChange,
      onStatus: (next) => {
        desk.collabStatus = next;
        desk.drawBar();
      },
      onPeers: (list) => {
        desk.peers = list;
        desk.drawPeers();
      },
      onSectionSettings: desk.openSectionSettings,
    });
    desk.agentBanner = followAgent({
      siteId: desk.siteState.site?.id ?? null,
      canManage: desk.siteState.rights.manage,
      signal,
      onChange: (locked) => {
        if (locked === desk.agentLocked) return;
        desk.agentLocked = locked;
        desk.siteEditor.setReadOnly(locked);
        desk.drawBar();
        desk.drawPanels();
      },
    });
  }

  load();
});
