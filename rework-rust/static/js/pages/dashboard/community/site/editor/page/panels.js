// The panels: what opens them, and what their fields change.
import { openAssetPicker } from '../asset_picker.js';
import { insertSection } from '../section_commands.js';
import { m } from '../texts.js';

export function addPanels(desk) {
  // ─── Panels ──────────────────────────────────────────────────────────────────

  function togglePanel(which, tab) {
    if (which === 'add') {
      desk.addOpen = !desk.addOpen;
      if (desk.narrow && desk.addOpen) desk.rightOpen = false;
    } else {
      desk.rightOpen = tab && tab !== desk.rightTab ? true : !desk.rightOpen;
      if (tab) desk.rightTab = tab;
      if (desk.narrow && desk.rightOpen) desk.addOpen = false;
    }
    desk.drawPanels();
  }

  function addSection(preset) {
    if (!desk.editor) return;
    const name = desk.siteState?.site?.name ?? '';
    insertSection(desk.editor, preset.build({ siteName: name || desk.siteState?.guild?.name || m.ste_default_server_name() }), desk.activeSection?.pos ?? null);
    if (desk.narrow) desk.addOpen = false;
    // A section with an image background opens on its settings, to choose the image.
    if (preset.id === 'hero-image') {
      desk.rightTab = 'section';
      desk.rightOpen = true;
    }
    desk.drawPanels();
  }

  function addElement(item) {
    desk.siteEditor?.runElement(item);
    if (desk.narrow) desk.addOpen = false;
    desk.drawPanels();
  }

  function openSectionSettings() {
    desk.rightTab = 'section';
    desk.rightOpen = true;
    if (desk.narrow) desk.addOpen = false;
    desk.drawPanels();
  }

  function pickCover() {
    openAssetPicker({
      mayDelete: desk.siteState.rights.manage,
      picked: (asset) => {
        desk.setField('coverUrl', asset.url);
        desk.drawCover();
      },
    });
  }

  function listen() {
    desk.title.addEventListener('input', () => desk.setField('title', desk.title.value));
    desk.slug.addEventListener('change', () => desk.setField('slug', desk.slug.value));
    desk.visibility.addEventListener('change', () => {
      desk.setField('visibility', desk.visibility.value);
      desk.drawRoles();
    });
    desk.parent.addEventListener('change', () => desk.setField('parentId', desk.parent.value || null));
    desk.excerpt.addEventListener('input', () => desk.setField('excerpt', desk.excerpt.value));
    desk.tags.addEventListener('change', desk.commitTags);
    desk.pageIcon.addEventListener('change', () => desk.setField('icon', desk.pageIcon.value || null));
    desk.comments.addEventListener('change', () => desk.setField('commentsEnabled', desk.comments.checked));
    desk.seoTitle.addEventListener('input', () => desk.setField('seoTitle', desk.seoTitle.value || null));
    desk.seoDescription.addEventListener('input', () => desk.setField('seoDescription', desk.seoDescription.value || null));
    for (const picks of desk.root.querySelectorAll('[data-cover-picks]')) picks.addEventListener('click', pickCover);
    desk.one('[data-cover-removes]').addEventListener('click', () => {
      desk.setField('coverUrl', null);
      desk.drawCover();
    });

    desk.one('[data-history]').addEventListener('click', desk.openHistory);
    desk.one('[data-preview]').addEventListener('click', desk.preview);
    desk.publishes.addEventListener('click', desk.publish);
    desk.one('[data-unpublish]').addEventListener('click', desk.unpublish);
    desk.one('[data-delete]').addEventListener('click', desk.remove);
    desk.one('[data-schedule]').addEventListener('click', () => {
      desk.scheduleAt.min = new Date(Date.now() + 5 * 60_000).toISOString().slice(0, 16);
      desk.unschedules.hidden = !desk.page.scheduledAt;
      desk.scheduling.showModal();
    });
    desk.scheduleAt.addEventListener('input', () => (desk.scheduleConfirms.disabled = !desk.scheduleAt.value));
    desk.scheduleConfirms.addEventListener('click', () => desk.schedule(desk.scheduleAt.value));
    desk.unschedules.addEventListener('click', () => desk.schedule(null));

    desk.one('[data-left-closes]').addEventListener('click', () => {
      desk.addOpen = false;
      desk.drawPanels();
    });
    desk.one('[data-right-closes]').addEventListener('click', () => {
      desk.rightOpen = false;
      desk.drawPanels();
    });
    for (const tab of desk.root.querySelectorAll('[data-right-tab]')) {
      tab.addEventListener('click', () => {
        desk.rightTab = tab.dataset.rightTab;
        desk.drawPanels();
      });
    }
    for (const each of desk.root.querySelectorAll('[data-dock]')) {
      each.addEventListener('click', () => (each.dataset.dock === 'add' ? togglePanel('add') : togglePanel('right', each.dataset.dock)));
    }
    for (const each of desk.root.querySelectorAll('[data-device]')) {
      each.addEventListener('click', () => {
        desk.device = each.dataset.device;
        desk.siteEditor?.setDevice(desk.device);
        desk.drawPanels();
      });
    }

    const query = window.matchMedia('(max-width: 900px)');
    const sync = () => {
      desk.narrow = query.matches;
      // On a phone, the drawers start closed: the page first.
      if (desk.narrow) desk.addOpen = desk.rightOpen = false;
      desk.drawPanels();
    };
    sync();
    query.addEventListener('change', sync, { signal: desk.signal });
  }

  Object.assign(desk, { addSection, addElement, openSectionSettings, listen });
}
