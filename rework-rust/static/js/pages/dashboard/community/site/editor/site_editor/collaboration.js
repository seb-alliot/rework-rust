// The editor itself, written alone or with several.
import {
  BubbleMenu,
  Collaboration,
  CollaborationCaret,
  Editor,
  NodeSelection,
  Placeholder,
  StarterKit,
  Subscript,
  Superscript,
  TableKit,
  TaskItem,
  TaskList,
  WebsocketProvider,
  Y,
} from 'kotbo/rich-editor';
import { normalizeSiteDocument, sectionizeSiteDocument } from 'kotbo/site';
import { h } from '../dom.js';
import { toast } from '../notices.js';
import { deleteSection, duplicateSection, moveSection, startNodeDrag } from '../section_commands.js';
import { siteCollabUrl } from '../site_api.js';
import {
  ActiveSection,
  Banner,
  Callout,
  Column,
  Faq,
  FaqItem,
  Gallery,
  Grid,
  GridCell,
  ModuleNode,
  Section,
  SiteButton,
  SiteDocumentNode,
  SiteHighlight,
  SiteImage,
  SiteNodesBridge,
  SiteTextAlign,
  Testimonial,
  Testimonials,
  Toc,
  Video,
  collaboratorSelection,
  isAllowedSiteUri,
} from '../site_nodes.js';
import { SlashMenu } from '../slash_menu.js';
import { m } from '../texts.js';

const imageFiles = (list) => [...(list ?? [])].filter((file) => file.type.startsWith('image/'));

/** What the nodes of the page say, by the names `label` reads. */
const nodeLabels = () => ({
  configure: m.ste_configure(),
  moduleOff: m.ste_block_unavailable(),
  caption: m.ste_caption_placeholder(),
  altText: m.ste_alt_text(),
  width_small: m.ste_width_small(),
  width_medium: m.ste_width_medium(),
  width_wide: m.ste_width_wide(),
  width_full: m.ste_width_full(),
  calloutStyle: m.ste_callout_style(),
  sectionDrag: m.ste_section_drag(),
  sectionUp: m.ste_move_up(),
  sectionDown: m.ste_move_down(),
  sectionDuplicate: m.ste_duplicate(),
  sectionDelete: m.ste_section_delete(),
  cellSettings: m.ste_cell_title(),
  buttonEmpty: m.ste_button_default(),
  faqQuestion: m.ste_faq_question(),
  video: m.ste_item_video(),
  toc: m.ste_item_toc(),
  tocSummary: m.ste_item_toc_desc(),
  sectionSettings: m.ste_section_settings(),
  gallery: m.ste_item_gallery(),
  galleryCount: m.ste_sum_gallery({ count: '{count}' }),
  testimonialAvatar: m.ste_testimonial_avatar(),
  testimonialName: m.ste_testimonial_name(),
  testimonialRole: m.ste_testimonial_role(),
});

/** The caret of another editor, as `CollaborationCaret` draws it, its colour set without a `style` attribute. */
function collaboratorCaret(user) {
  const caret = h('span', { class: 'collaboration-carets__caret', style: { 'border-color': user.color } });
  caret.append(h('div', { class: 'collaboration-carets__label', style: { 'background-color': user.color } }, user.name));
  return caret;
}

export function addCollaboration(site) {
  // ─── The editor, with several or alone ─────────────────────────────────────

  function createEditor(mode) {
    const extensions = [
      StarterKit.configure({
        document: false,
        heading: { levels: [1, 2, 3, 4] },
        undoRedo: mode === 'collab' ? false : undefined,
        link: { openOnClick: false, autolink: true, isAllowedUri: (url) => isAllowedSiteUri(url), HTMLAttributes: { rel: 'noopener noreferrer' } },
      }),
      SiteTextAlign.configure({ types: ['heading', 'paragraph'] }),
      Subscript,
      Superscript,
      TaskList,
      TaskItem.configure({ nested: true }),
      TableKit.configure({ table: { resizable: false } }),
      Placeholder.configure({
        placeholder: ({ node }) => (node.type.name === 'heading' ? m.ste_placeholder_heading() : m.ste_placeholder()),
        includeChildren: false,
      }),
      SiteDocumentNode,
      ActiveSection,
      Section,
      Column,
      SiteHighlight,
      SiteImage,
      Callout,
      Grid,
      GridCell,
      SiteButton,
      Faq,
      FaqItem,
      Video,
      Toc,
      Banner,
      Gallery,
      Testimonials,
      Testimonial,
      ModuleNode,
      SiteNodesBridge.configure({ labels: nodeLabels(), describeModule: site.describeModule }),
      SlashMenu.configure({
        emptyLabel: m.ste_slash_empty(),
        items: site.elementItems,
      }),
      BubbleMenu.configure({
        element: site.bubble,
        shouldShow: ({ state, editor: shown }) => !state.selection.empty && !(state.selection instanceof NodeSelection) && shown.isEditable,
      }),
    ];
    if (mode === 'collab' && site.ydoc && site.provider) {
      extensions.push(Collaboration.configure({ document: site.ydoc, field: 'default' }));
      extensions.push(CollaborationCaret.configure({ provider: site.provider, user: site.user, render: collaboratorCaret, selectionRender: collaboratorSelection }));
    }

    const instance = new Editor({
      element: site.host,
      extensions,
      injectCSS: false,
      editable: !site.readOnly,
      content: mode === 'solo' ? sectionizeSiteDocument(normalizeSiteDocument(site.initialContent)) : undefined,
      editorProps: {
        attributes: { class: 'site-prose', spellcheck: 'true' },
        handlePaste: (_view, event) => {
          const files = imageFiles(event.clipboardData?.files);
          if (files.length === 0) return false;
          files.forEach((file) => site.insertUploaded(file));
          return true;
        },
        handleDrop: (view, event) => {
          const files = imageFiles(event.dataTransfer?.files);
          if (files.length === 0) return false;
          const coords = view.posAtCoords({ left: event.clientX, top: event.clientY });
          files.forEach((file) => site.insertUploaded(file, coords?.pos));
          return true;
        },
      },
      onTransaction: ({ editor: changed, transaction }) => {
        site.drawBubble();
        site.trackActiveSection(changed);
        if (site.blockHandle && transaction.docChanged) {
          site.blockHandle = site.locateBlock(transaction.mapping.map(site.blockHandle.pos));
          site.drawHandle();
        }
      },
      onSelectionUpdate: ({ editor: changed }) => {
        // By finger, no hovering: the handle follows the cursor.
        if (!site.blockMenuOpen) {
          site.blockHandle = site.locateBlock(changed.state.selection.from) ?? site.blockHandle;
          site.drawHandle();
        }
      },
      onUpdate: ({ editor: changed }) => {
        if (mode === 'solo') site.given.onChange?.(normalizeSiteDocument(changed.getJSON()));
      },
    });
    instance.storage.siteNodes.onConfigure = (request) => site.setConfigRequest(request);
    instance.storage.siteNodes.onSectionDrag = (pos, event) => startNodeDrag(instance, pos, event);
    instance.storage.siteNodes.onSectionAction = (action, pos) => {
      if (action === 'up') moveSection(instance, pos, -1);
      else if (action === 'down') moveSection(instance, pos, 1);
      else if (action === 'duplicate') duplicateSection(instance, pos);
      else if (action === 'delete') deleteSection(instance, pos);
      else if (action === 'settings') {
        instance.chain().setNodeSelection(pos).run();
        site.given.onSectionSettings?.(pos);
      }
    };
    site.setEditor(instance);
  }

  function teardownCollab() {
    if (site.syncTimer) clearTimeout(site.syncTimer);
    site.syncTimer = null;
    site.provider?.destroy();
    site.provider = null;
    site.ydoc?.destroy();
    site.ydoc = null;
  }

  function startSolo() {
    teardownCollab();
    site.given.onStatus?.('solo');
    createEditor('solo');
  }

  function startCollab() {
    site.ydoc = new Y.Doc();
    site.provider = new WebsocketProvider(siteCollabUrl(site.guildId), site.pageId, site.ydoc, { disableBc: true, maxBackoffTime: 5000 });
    site.provider.awareness.setLocalStateField('user', site.user);
    site.given.onStatus?.('connecting');
    let synced = false;
    site.provider.on('status', ({ status }) => {
      if (synced) site.given.onStatus?.(status === 'connected' ? 'connected' : 'disconnected');
    });
    site.provider.on('sync', (isSynced) => {
      if (!isSynced || synced || site.destroyed) return;
      synced = true;
      if (site.syncTimer) clearTimeout(site.syncTimer);
      site.given.onStatus?.('connected');
      createEditor('collab');
    });
    site.provider.on('connection-close', (event) => {
      // The draft was replaced (a revision restored): start over.
      if (event?.code === 4409 && !site.destroyed) {
        site.editor?.destroy();
        site.setEditor(null);
        teardownCollab();
        startCollab();
      }
    });
    site.provider.awareness.on('change', () => {
      const peers = [...(site.provider?.awareness.getStates().entries() ?? [])]
        .filter(([id]) => id !== site.provider?.awareness.clientID)
        .map(([, state]) => state.user)
        .filter((peer) => Boolean(peer?.name));
      site.given.onPeers?.(peers);
    });
    // No synchronization in time: the editor goes on alone rather than stay empty.
    site.syncTimer = setTimeout(() => {
      if (!synced && !site.destroyed) {
        toast.info(m.ste_collab_unavailable());
        startSolo();
      }
    }, 6000);
  }

  Object.assign(site, { teardownCollab, startSolo, startCollab });
}
