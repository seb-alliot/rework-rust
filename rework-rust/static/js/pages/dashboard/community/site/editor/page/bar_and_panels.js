// What the bar and the panels show.
import { check, h } from '../dom.js';
import { dateLocale, m } from '../texts.js';

export function addDrawing(desk) {
  function drawBar() {
    // A save may end once the page is left: the title is the next one's.
    if (desk.signal.aborted) return;
    const { label, tone } = desk.status();
    const pill = desk.one('[data-status]');
    pill.textContent = label;
    pill.className = `spe-pill spe-pill-${tone}`;
    desk.one('[data-save]').textContent = desk.saving ? m.ste_saving() : desk.collabStatus === 'connected' ? m.ste_saved_live() : desk.lastSavedAt ? m.ste_saved_at({ time: desk.lastSavedAt.toLocaleTimeString(dateLocale(), { timeStyle: 'short' }) }) : '';
    desk.one('[data-offline]').hidden = desk.collabStatus !== 'disconnected';
    desk.title.readOnly = desk.agentLocked;
    desk.one('[data-back]').href = desk.kindRoot();

    const address = desk.publicUrl();
    const view = desk.one('[data-view]');
    view.hidden = !(address && desk.page.publishedAt);
    if (address) view.href = address;

    const nothingNew = Boolean(desk.page.publishedAt) && !desk.page.hasUnpublishedChanges;
    desk.publishes.disabled = desk.publishing || desk.agentLocked || nothingNew;
    desk.publishes.title = desk.agentLocked ? m.ste_reason_agent_locked() : nothingNew ? m.ste_reason_nothing_to_publish() : '';
    desk.one('[data-publish-label]').textContent = desk.page.publishedAt ? m.ste_publish_changes() : m.ste_publish();

    desk.one('#spe-slug-help').textContent = address ?? '';
    desk.one('[data-unpublish]').hidden = !desk.page.publishedAt;
    document.title = `${desk.page.title || m.ste_editor_title()} · Kotbo`;
  }

  function drawPeers() {
    const list = desk.one('[data-peers]');
    list.hidden = desk.peers.length === 0;
    list.replaceChildren(
      ...desk.peers.slice(0, 5).map((peer) => h('li', { title: peer.name, style: { '--peer': peer.color } }, peer.name.slice(0, 1).toUpperCase())),
      ...(desk.peers.length > 5 ? [h('li', { class: 'spe-peers-more' }, `+${desk.peers.length - 5}`)] : []),
    );
  }

  function drawPanels() {
    desk.left.hidden = !desk.addOpen;
    desk.right.hidden = !desk.rightOpen;
    desk.left.inert = desk.right.inert = desk.agentLocked;
    for (const tab of desk.root.querySelectorAll('[data-right-tab]')) {
      const isPicked = tab.dataset.rightTab === desk.rightTab;
      tab.setAttribute('aria-selected', String(isPicked));
      tab.tabIndex = isPicked ? 0 : -1;
    }
    desk.one('[data-section-panel]').hidden = desk.rightTab !== 'section';
    desk.one('[data-page-panel]').hidden = desk.rightTab !== 'page';
    const pressed = { add: desk.addOpen, section: desk.rightOpen && desk.rightTab === 'section', page: desk.rightOpen && desk.rightTab === 'page' };
    for (const each of desk.root.querySelectorAll('[data-dock]')) each.setAttribute('aria-pressed', String(pressed[each.dataset.dock]));
    for (const each of desk.root.querySelectorAll('[data-device]')) each.setAttribute('aria-pressed', String(each.dataset.device === desk.device));
    if (desk.addOpen && desk.siteEditor && desk.editor) desk.addPanel?.show(desk.siteEditor.elementItems());
  }

  function drawRoles() {
    desk.one('[data-roles]').hidden = desk.page.visibility !== 'ROLES';
    desk.one('[data-roles-list]').replaceChildren(...(desk.catalog?.roles ?? []).map((role) => {
      const name = h('span', { style: { color: role.color === '#000000' ? 'inherit' : role.color } }, `@${role.name}`);
      return check(name, desk.page.visibleRoleIds.includes(role.id), () => desk.toggleRole(role.id));
    }));
  }

  function drawCover() {
    const image = desk.one('[data-cover-image]');
    image.hidden = !desk.page.coverUrl;
    if (desk.page.coverUrl) image.src = desk.page.coverUrl;
    desk.one('[data-cover-set]').hidden = !desk.page.coverUrl;
    desk.one('[data-cover-unset]').hidden = Boolean(desk.page.coverUrl);
  }

  /** The settings of the page, written once it is read. */
  function fillPage() {
    desk.title.value = desk.page.title;
    desk.slug.value = desk.page.slug;
    desk.visibility.value = desk.page.visibility;
    desk.one('[data-parent]').hidden = desk.page.kind !== 'WIKI';
    const wikiParents = (desk.siteState?.pages ?? []).filter((each) => each.kind === 'WIKI' && each.id !== desk.page.id);
    desk.parent.append(...wikiParents.map((each) => h('option', { value: each.id }, each.title)));
    desk.parent.value = desk.page.parentId ?? '';
    desk.excerpt.value = desk.page.excerpt ?? '';
    desk.one('#spe-excerpt-help').textContent = desk.page.kind === 'BLOG' ? m.ste_excerpt_hint_blog() : m.ste_excerpt_hint();
    desk.one('[data-tags]').hidden = desk.page.kind === 'PAGE';
    desk.tags.value = desk.page.tags.join(', ');
    desk.pageIcon.value = desk.page.icon ?? '';
    desk.one('[data-comments]').hidden = desk.page.kind !== 'BLOG';
    desk.comments.checked = desk.page.commentsEnabled;
    desk.seoTitle.value = desk.page.seoTitle ?? '';
    desk.seoDescription.value = desk.page.seoDescription ?? '';
    desk.one('[data-module-off]').hidden = desk.siteState.modules.site;
    drawRoles();
    drawCover();
  }

  Object.assign(desk, { drawBar, drawPeers, drawPanels, drawRoles, drawCover, fillPage });
}
