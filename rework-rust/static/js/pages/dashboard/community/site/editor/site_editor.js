// The WYSIWYG editor of a site page, as `SiteEditor.svelte`.
//
// The page is edited as it will show: a canvas with the colours and fonts of
// the site's theme. A floating bar on the selection, the `/` menu to insert a
// block, Markdown shortcuts while typing (TipTap's), pasted or dropped images
// uploaded at once.
//
// With several: the document lives in Yjs, synchronized by the API's server
// (y-websocket protocol), with each one's cursor and name. When the connection
// doesn't come, the editor goes on alone, on the draft, and the page saves by
// the usual API.
//
// TipTap is made with `injectCSS: false`: the page's policy has no place for
// the `<style>` it would add, and its rules are in the page's stylesheet.
import {
  BubbleMenu, Collaboration, CollaborationCaret, Editor, NodeSelection, Placeholder, StarterKit, Subscript, Superscript, TableKit, TaskItem,
  TaskList, TextSelection, WebsocketProvider, Y,
} from 'kotbo/rich-editor';
import {
  SITE_HIGHLIGHT_COLORS, isSiteModuleKey, normalizeSiteDocument, resolveSiteTheme, sanitizeSiteHref, sectionizeSiteDocument,
  siteFontStylesheetUrl, sitePaletteVars,
} from 'kotbo/site';
import { openAssetPicker } from './asset_picker.js';
import { h, icon } from './dom.js';
import { openNodeSettings } from './node_settings.js';
import { toast } from './notices.js';
import {
  blockAt, deleteBlock, deleteSection, duplicateBlock, duplicateSection, moveBlock, moveSection, sectionAt, startNodeDrag,
} from './section_commands.js';
import { siteCollabUrl, uploadSiteAsset } from './site_api.js';
import { MODULE_ICONS, buildSlashItems, moduleLabel, moduleSummary } from './site_blocks.js';
import {
  ActiveSection, Banner, Callout, Column, Faq, FaqItem, Gallery, Grid, GridCell, ModuleNode, Section, SiteButton, SiteDocumentNode,
  SiteHighlight, SiteImage, SiteNodesBridge, SiteTextAlign, Testimonial, Testimonials, Toc, Video, collaboratorSelection, isAllowedSiteUri,
} from './site_nodes.js';
import { SlashMenu } from './slash_menu.js';
import { m, siteErrorMessage } from './texts.js';

const pageHref = (page) => (page.kind === 'WIKI' ? `/~/wiki/${page.slug}` : page.kind === 'BLOG' ? `/~/blog/${page.slug}` : `/~/${page.slug}`);
const imageFiles = (list) => [...(list ?? [])].filter((file) => file.type.startsWith('image/'));

/** The caret of another editor, as `CollaborationCaret` draws it, its colour set without a `style` attribute. */
function collaboratorCaret(user) {
  const caret = h('span', { class: 'collaboration-carets__caret', style: { 'border-color': user.color } });
  caret.append(h('div', { class: 'collaboration-carets__label', style: { 'background-color': user.color } }, user.name));
  return caret;
}

/**
 * `given`: `guildId`, `pageId`, `initialContent`, `collaborative`, `wide`,
 * `user` (`{name, color}`), `catalog`, `pages`, `theme`, `themeSettings`,
 * `canManageAssets`, and what the page hears: `onEditor(editor)`,
 * `onActiveSection(section)`, `onChange(doc)` (alone only: with several, the
 * server saves), `onStatus(status)`, `onPeers(peers)`, `onSectionSettings(pos)`.
 */
export function createSiteEditor(given) {
  const wrap = document.querySelector('[data-canvas-wrap]');
  const canvas = wrap.querySelector('[data-canvas]');
  const host = wrap.querySelector('[data-canvas-host]');
  const handle = wrap.querySelector('[data-block-handle]');
  const grip = handle.querySelector('.site-block-grip');
  const blockMenu = handle.querySelector('.site-block-menu');
  const bubble = document.querySelector('[data-bubble]');
  const { guildId, pageId, initialContent, collaborative = true, wide = false, user, catalog, pages, canManageAssets = false } = given;

  let editor = null;
  let readOnly = false;
  let activeSection = null;
  let configRequest = null;
  let pickerCallback = null;
  let videoCallback = null;
  let linkOpen = false;
  let linkValue = '';
  let linkPage = '';
  let ydoc = null;
  let provider = null;
  let syncTimer = null;
  let destroyed = false;
  let blockHandle = null;
  let blockMenuOpen = false;

  // ─── The canvas, in the site's theme ───────────────────────────────────────

  const resolved = resolveSiteTheme(given.theme, given.themeSettings);
  const canvasStyle = [
    // The palette the site shows by default (the light one when the mode follows the device).
    sitePaletteVars(resolved.initial),
    `--site-accent:${resolved.accent}`,
    `--site-on-accent:${resolved.onAccent}`,
    `--site-radius:${resolved.radius}px`,
    `--site-font:"${resolved.font}"`,
    `--site-heading-font:"${resolved.headingFont}"`,
  ].join(';');
  for (const declared of canvasStyle.split(';')) {
    const at = declared.indexOf(':');
    canvas.style.setProperty(declared.slice(0, at), declared.slice(at + 1));
  }
  canvas.classList.toggle('is-wide', wide);
  const fonts = h('link', { rel: 'stylesheet', href: siteFontStylesheetUrl(resolved) });
  document.head.append(fonts);

  function setEditor(next) {
    editor = next;
    given.onEditor?.(editor);
    drawBubble();
    drawHandle();
  }

  function setConfigRequest(request) {
    configRequest = request;
    if (!request) return;
    openNodeSettings(request, {
      catalog,
      pages,
      onSave: saveNode,
      pickAsset: (onPick) => pickAsset(onPick),
      onClose: () => (configRequest = null),
    });
  }

  function pickAsset(onPick) {
    pickerCallback = onPick;
    openAssetPicker({
      mayDelete: canManageAssets,
      picked: (asset) => {
        pickerCallback?.(asset.url);
        pickerCallback = null;
      },
    });
  }

  function describeModule(key, config) {
    if (!isSiteModuleKey(key)) return { label: key, summary: '', icon: 'puzzle', available: true };
    const block = catalog?.blocks.find((each) => each.key === key);
    return { label: moduleLabel(key), summary: moduleSummary(key, config, catalog), icon: MODULE_ICONS[key], available: block?.available !== false };
  }

  function insertUploaded(file, at) {
    uploadSiteAsset(file)
      .then((asset) => {
        const chain = editor?.chain().focus();
        if (!chain) return;
        const image = { type: 'image', attrs: { src: asset.url, alt: '', caption: '', width: 'wide' } };
        (typeof at === 'number' ? chain.insertContentAt(at, image) : chain.insertContent(image)).run();
      })
      .catch((problem) => toast.error(siteErrorMessage(problem)));
  }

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
      SiteNodesBridge,
      SlashMenu.configure({
        emptyLabel: m.ste_slash_empty(),
        items: elementItems,
      }),
      BubbleMenu.configure({
        element: bubble,
        shouldShow: ({ state, editor: shown }) => !state.selection.empty && !(state.selection instanceof NodeSelection) && shown.isEditable,
      }),
    ];
    if (mode === 'collab' && ydoc && provider) {
      extensions.push(Collaboration.configure({ document: ydoc, field: 'default' }));
      extensions.push(CollaborationCaret.configure({ provider, user, render: collaboratorCaret, selectionRender: collaboratorSelection }));
    }

    const instance = new Editor({
      element: host,
      extensions,
      injectCSS: false,
      editable: !readOnly,
      content: mode === 'solo' ? sectionizeSiteDocument(normalizeSiteDocument(initialContent)) : undefined,
      editorProps: {
        attributes: { class: 'site-prose', spellcheck: 'true' },
        handlePaste: (_view, event) => {
          const files = imageFiles(event.clipboardData?.files);
          if (files.length === 0) return false;
          files.forEach((file) => insertUploaded(file));
          return true;
        },
        handleDrop: (view, event) => {
          const files = imageFiles(event.dataTransfer?.files);
          if (files.length === 0) return false;
          const coords = view.posAtCoords({ left: event.clientX, top: event.clientY });
          files.forEach((file) => insertUploaded(file, coords?.pos));
          return true;
        },
      },
      onTransaction: ({ editor: changed, transaction }) => {
        drawBubble();
        trackActiveSection(changed);
        if (blockHandle && transaction.docChanged) {
          blockHandle = locateBlock(transaction.mapping.map(blockHandle.pos));
          drawHandle();
        }
      },
      onSelectionUpdate: ({ editor: changed }) => {
        // By finger, no hovering: the handle follows the cursor.
        if (!blockMenuOpen) {
          blockHandle = locateBlock(changed.state.selection.from) ?? blockHandle;
          drawHandle();
        }
      },
      onUpdate: ({ editor: changed }) => {
        if (mode === 'solo') given.onChange?.(normalizeSiteDocument(changed.getJSON()));
      },
    });
    instance.storage.siteNodes.onConfigure = (request) => setConfigRequest(request);
    instance.storage.siteNodes.describeModule = describeModule;
    instance.storage.siteNodes.onSectionDrag = (pos, event) => startNodeDrag(instance, pos, event);
    instance.storage.siteNodes.onSectionAction = (action, pos) => {
      if (action === 'up') moveSection(instance, pos, -1);
      else if (action === 'down') moveSection(instance, pos, 1);
      else if (action === 'duplicate') duplicateSection(instance, pos);
      else if (action === 'delete') deleteSection(instance, pos);
      else if (action === 'settings') {
        instance.chain().setNodeSelection(pos).run();
        given.onSectionSettings?.(pos);
      }
    };
    instance.storage.siteNodes.labels = {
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
    };
    setEditor(instance);
  }

  function teardownCollab() {
    if (syncTimer) clearTimeout(syncTimer);
    syncTimer = null;
    provider?.destroy();
    provider = null;
    ydoc?.destroy();
    ydoc = null;
  }

  function startSolo() {
    teardownCollab();
    given.onStatus?.('solo');
    createEditor('solo');
  }

  function startCollab() {
    ydoc = new Y.Doc();
    provider = new WebsocketProvider(siteCollabUrl(guildId), pageId, ydoc, { disableBc: true, maxBackoffTime: 5000 });
    provider.awareness.setLocalStateField('user', user);
    given.onStatus?.('connecting');
    let synced = false;
    provider.on('status', ({ status }) => {
      if (synced) given.onStatus?.(status === 'connected' ? 'connected' : 'disconnected');
    });
    provider.on('sync', (isSynced) => {
      if (!isSynced || synced || destroyed) return;
      synced = true;
      if (syncTimer) clearTimeout(syncTimer);
      given.onStatus?.('connected');
      createEditor('collab');
    });
    provider.on('connection-close', (event) => {
      // The draft was replaced (a revision restored): start over.
      if (event?.code === 4409 && !destroyed) {
        editor?.destroy();
        setEditor(null);
        teardownCollab();
        startCollab();
      }
    });
    provider.awareness.on('change', () => {
      const peers = [...(provider?.awareness.getStates().entries() ?? [])]
        .filter(([id]) => id !== provider?.awareness.clientID)
        .map(([, state]) => state.user)
        .filter((peer) => Boolean(peer?.name));
      given.onPeers?.(peers);
    });
    // No synchronization in time: the editor goes on alone rather than stay empty.
    syncTimer = setTimeout(() => {
      if (!synced && !destroyed) {
        toast.info(m.ste_collab_unavailable());
        startSolo();
      }
    }, 6000);
  }

  /** What the `/` menu and the `+ Add` panel know how to put. */
  function elementItems() {
    return buildSlashItems({
      catalog,
      pickImage: (insertAt) => pickAsset(insertAt),
      pickVideo: (insert) => {
        videoCallback = insert;
        setConfigRequest({ type: 'video', pos: -1, attrs: { provider: 'youtube', videoId: '', caption: '' } });
      },
      configureAt: (type, pos, attrs) => setConfigRequest({ type, pos, attrs }),
    });
  }

  /**
   * Puts an element at the cursor. A whole section selected (just inserted, or
   * picked by its bar) is never replaced: the cursor first goes into its first
   * column.
   */
  function runElement(item) {
    if (!editor) return;
    const { selection, doc } = editor.state;
    if (selection instanceof NodeSelection) {
      editor.view.dispatch(editor.state.tr.setSelection(TextSelection.near(doc.resolve(Math.min(selection.from + 1, doc.content.size)))));
    }
    const at = editor.state.selection.from;
    item.run(editor, { from: at, to: at });
  }

  /** Opens the settings of the first `type` node of a section (gallery, video…). */
  function configureFirst(sectionPos, type) {
    const section = editor?.state.doc.nodeAt(sectionPos);
    if (!editor || !section) return;
    section.descendants((node, offset) => {
      if (configRequest || node.type.name !== type) return !configRequest;
      setConfigRequest({ type, pos: sectionPos + 1 + offset, attrs: { ...node.attrs } });
      return false;
    });
  }

  function saveNode(pos, attrs) {
    if (!editor) return;
    if (pos < 0 && videoCallback) {
      videoCallback(attrs);
      videoCallback = null;
      return;
    }
    editor.chain().command(({ tr }) => {
      const node = tr.doc.nodeAt(pos);
      if (!node) return false;
      tr.setNodeMarkup(pos, undefined, { ...node.attrs, ...attrs });
      return true;
    }).run();
  }

  // ─── Sections and the handle of the blocks ─────────────────────────────────

  function trackActiveSection(changed) {
    const section = sectionAt(changed.state.doc, changed.state.selection.from);
    const next = section ? { pos: section.pos, index: section.index, attrs: { ...section.node.attrs } } : null;
    if (JSON.stringify(next) !== JSON.stringify(activeSection)) {
      activeSection = next;
      given.onActiveSection?.(activeSection);
    }
  }

  /** The handle of the block holding `pos`, in the left margin of the block. */
  function locateBlock(pos) {
    if (!editor) return null;
    const block = blockAt(editor.state.doc, pos);
    if (!block) return null;
    const dom = editor.view.nodeDOM(block.pos);
    if (!(dom instanceof HTMLElement)) return null;
    const rect = dom.getBoundingClientRect();
    const base = wrap.getBoundingClientRect();
    return { pos: block.pos, top: rect.top - base.top, left: Math.max(0, rect.left - base.left - 30) };
  }

  function drawHandle() {
    const isShown = Boolean(blockHandle && editor && !readOnly);
    handle.hidden = !isShown;
    if (!isShown) blockMenuOpen = false;
    else {
      handle.style.setProperty('top', `${blockHandle.top}px`);
      handle.style.setProperty('left', `${blockHandle.left}px`);
    }
    grip.setAttribute('aria-expanded', String(blockMenuOpen));
    blockMenu.hidden = !blockMenuOpen;
  }

  wrap.addEventListener('mousemove', (event) => {
    if (!editor || blockMenuOpen || readOnly) return;
    const found = editor.view.posAtCoords({ left: event.clientX, top: event.clientY });
    if (!found) return;
    const next = locateBlock(found.inside >= 0 ? found.inside : found.pos);
    if (next) {
      blockHandle = next;
      drawHandle();
    }
  });

  function blockAction(run) {
    if (!editor || !blockHandle) return;
    run(editor, blockHandle.pos);
    blockMenuOpen = false;
    drawHandle();
    editor.commands.focus();
  }

  const BLOCK_ACTIONS = {
    up: (shown, pos) => moveBlock(shown, pos, 'up'),
    down: (shown, pos) => moveBlock(shown, pos, 'down'),
    left: (shown, pos) => moveBlock(shown, pos, 'left'),
    right: (shown, pos) => moveBlock(shown, pos, 'right'),
    duplicate: duplicateBlock,
    delete: deleteBlock,
  };
  grip.addEventListener('dragstart', (event) => editor && blockHandle && startNodeDrag(editor, blockHandle.pos, event));
  grip.addEventListener('click', () => {
    blockMenuOpen = !blockMenuOpen;
    drawHandle();
  });
  blockMenu.addEventListener('click', ({ target }) => {
    const action = target.closest('[data-block-action]')?.dataset.blockAction;
    if (action) blockAction(BLOCK_ACTIONS[action]);
  });

  // ─── The floating bar ──────────────────────────────────────────────────────

  const run = (command) => () => command(editor?.chain().focus())?.run();
  const tool = (key, title, content, onclick) => h('button', { class: 'site-bubble-btn', type: 'button', title, 'data-tool': key, onclick }, content);
  const marked = (tag, letter) => h(tag, {}, letter);

  const linkSelect = h('select', { class: 'site-bubble-select', 'aria-label': m.ste_link_page(), onchange: ({ currentTarget }) => {
    linkPage = currentTarget.value;
    drawBubble();
  } }, h('option', { value: '' }, m.ste_link_url()), pages.map((page) => h('option', { value: pageHref(page) }, page.title)));
  const linkInput = h('input', { class: 'site-bubble-input', type: 'text', placeholder: 'https://', 'aria-label': m.ste_link_url(), oninput: ({ currentTarget }) => (linkValue = currentTarget.value) });
  const linkForm = h('form', { class: 'site-bubble-link', hidden: true, onsubmit: (event) => {
    event.preventDefault();
    applyLink();
  } },
  linkSelect,
  linkInput,
  h('button', { class: 'site-bubble-btn', type: 'submit' }, m.ste_link_apply()),
  h('button', { class: 'site-bubble-btn', type: 'button', 'aria-label': m.common_close(), onclick: () => {
    linkOpen = false;
    drawBubble();
  } }, '×'));

  const tableTools = h('span', { class: 'site-bubble-table', hidden: true },
    h('span', { class: 'site-bubble-sep', 'aria-hidden': 'true' }),
    tool('', m.ste_table_row(), icon('row-add', 16), run((chain) => chain?.addRowAfter())),
    tool('', m.ste_table_col(), icon('col-add', 16), run((chain) => chain?.addColumnAfter())),
    tool('', m.ste_table_del_row(), icon('row-remove', 16), run((chain) => chain?.deleteRow())),
    tool('', m.ste_table_del_col(), icon('col-remove', 16), run((chain) => chain?.deleteColumn())),
    tool('', m.ste_table_delete(), icon('trash', 16), run((chain) => chain?.deleteTable())));

  const tools = h('span', { class: 'site-bubble-tools' },
    tool('bold', m.ste_fmt_bold(), marked('b', 'B'), run((chain) => chain?.toggleBold())),
    tool('italic', m.ste_fmt_italic(), marked('i', 'I'), run((chain) => chain?.toggleItalic())),
    tool('underline', m.ste_fmt_underline(), marked('u', 'U'), run((chain) => chain?.toggleUnderline())),
    tool('strike', m.ste_fmt_strike(), marked('s', 'S'), run((chain) => chain?.toggleStrike())),
    tool('code', m.ste_fmt_code(), '</>', run((chain) => chain?.toggleCode())),
    tool('link', m.ste_fmt_link(), icon('link', 16), openLink),
    h('span', { class: 'site-bubble-sep', 'aria-hidden': 'true' }),
    SITE_HIGHLIGHT_COLORS.map((color) => h('button', { class: `site-bubble-swatch hl-${color}`, type: 'button', title: m.ste_fmt_highlight(), 'aria-label': `${m.ste_fmt_highlight()} ${color}`, 'data-highlight': color, onclick: run((chain) => chain?.toggleMark('highlight', { color })) })),
    h('span', { class: 'site-bubble-sep', 'aria-hidden': 'true' }),
    [['left', 'align-left'], ['center', 'align-center'], ['right', 'align-right']].map(([align, glyph]) => h('button', { class: 'site-bubble-btn', type: 'button', title: m.ste_fmt_align(), 'data-align': align, onclick: run((chain) => chain?.setTextAlign(align)) }, icon(glyph, 16))),
    tool('sup', m.ste_fmt_sup(), 'x²', run((chain) => chain?.toggleSuperscript())),
    tool('sub', m.ste_fmt_sub(), 'x₂', run((chain) => chain?.toggleSubscript())),
    tableTools);
  bubble.replaceChildren(linkForm, tools);

  function press(element, isOn) {
    element.classList.toggle('is-on', isOn);
    element.setAttribute('aria-pressed', String(isOn));
  }

  function drawBubble() {
    linkForm.hidden = !editor || !linkOpen;
    tools.hidden = !editor || linkOpen;
    linkInput.hidden = Boolean(linkPage);
    if (!editor) return;
    const active = {
      bold: editor.isActive('bold'),
      italic: editor.isActive('italic'),
      underline: editor.isActive('underline'),
      strike: editor.isActive('strike'),
      code: editor.isActive('code'),
      link: editor.isActive('link'),
      sub: editor.isActive('subscript'),
      sup: editor.isActive('superscript'),
    };
    const align = ['center', 'right', 'justify'].find((each) => editor.isActive({ textAlign: each })) ?? 'left';
    const highlight = SITE_HIGHLIGHT_COLORS.find((color) => editor.isActive('highlight', { color })) ?? null;
    for (const each of tools.querySelectorAll('[data-tool]')) if (each.dataset.tool) press(each, active[each.dataset.tool]);
    for (const each of tools.querySelectorAll('[data-highlight]')) press(each, each.dataset.highlight === highlight);
    for (const each of tools.querySelectorAll('[data-align]')) press(each, each.dataset.align === align);
    tableTools.hidden = !editor.isActive('table');
  }

  function openLink() {
    linkValue = editor?.getAttributes('link').href ?? '';
    linkPage = '';
    linkInput.value = linkValue;
    linkSelect.value = '';
    linkOpen = true;
    drawBubble();
    linkInput.focus();
  }

  function applyLink() {
    if (!editor) return;
    const href = (linkPage || linkValue).trim();
    if (!href) {
      editor.chain().focus().extendMarkRange('link').unsetLink().run();
    } else if (sanitizeSiteHref(href)) {
      editor.chain().focus().extendMarkRange('link').setLink({ href }).run();
    } else {
      toast.error(m.ste_link_invalid());
      return;
    }
    linkOpen = false;
    drawBubble();
  }

  if (collaborative) startCollab();
  else startSolo();

  return {
    elementItems,
    runElement,
    configureFirst,
    get editor() {
      return editor;
    },
    /** Read-only: an agent holds the site. */
    setReadOnly(locked) {
      readOnly = locked;
      canvas.classList.toggle('is-readonly', readOnly);
      editor?.setEditable(!readOnly);
      drawHandle();
    },
    /** The width the canvas previews: `desktop` or `mobile`. */
    setDevice(device) {
      canvas.classList.toggle('is-mobile', device === 'mobile');
    },
    destroy() {
      destroyed = true;
      editor?.destroy();
      editor = null;
      teardownCollab();
      fonts.remove();
    },
  };
}
