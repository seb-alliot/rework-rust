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
import { wire } from 'kotbo/ai-help';
import { resolveSiteTheme, siteFontStylesheetUrl, sitePaletteVars } from 'kotbo/site';
import { h } from './dom.js';
import { addCollaboration } from './site_editor/collaboration.js';
import { addElements } from './site_editor/elements.js';
import { addBlockHandle } from './site_editor/block_handle.js';
import { addFloatingBar } from './site_editor/floating_bar.js';

/**
 * `given`: `guildId`, `pageId`, `initialContent`, `collaborative`, `wide`,
 * `user` (`{name, color}`), `catalog`, `pages`, `theme`, `themeSettings`,
 * `canManageAssets`, and what the page hears: `onEditor(editor)`,
 * `onActiveSection(section)`, `onChange(doc)` (alone only: with several, the
 * server saves), `onStatus(status)`, `onPeers(peers)`, `onSectionSettings(pos)`.
 */
export function createSiteEditor(given) {
  // What the modules of `site_editor/` share: the editor, what is open over it, and what each can do.
  const site = {};

  const wrap = document.querySelector('[data-canvas-wrap]');
  const canvas = wrap.querySelector('[data-canvas]');
  const host = wrap.querySelector('[data-canvas-host]');
  const handle = wrap.querySelector('[data-block-handle]');
  const grip = handle.querySelector('.site-block-grip');
  const blockMenu = handle.querySelector('.site-block-menu');
  const bubble = document.querySelector('[data-bubble]');
  const { guildId, pageId, initialContent, collaborative = true, wide = false, user, catalog, pages, canManageAssets = false } = given;

  site.editor = null;
  site.readOnly = false;
  site.activeSection = null;
  site.configRequest = null;
  site.pickerCallback = null;
  site.videoCallback = null;
  site.linkOpen = false;
  site.linkValue = '';
  site.linkPage = '';
  site.ydoc = null;
  site.provider = null;
  site.syncTimer = null;
  site.destroyed = false;
  site.blockHandle = null;
  site.blockMenuOpen = false;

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

  // ─── The AI's help: it reads what is selected ─────────────────────────────

  const help = document.querySelector('[data-site-help]');
  const drawHelp = () => { help.hidden = !site.editor || site.readOnly; };
  wire(help.querySelector('[data-ai-help]'), {
    reads() {
      const { doc, selection } = site.editor.state;
      return doc.textBetween(selection.from, selection.to, '\n');
    },
    // Takes the place of the selection, or goes where the caret is: a paragraph a line.
    uses(text) {
      const paragraphs = text.split(/\n+/).filter(Boolean).map((line) => ({ type: 'paragraph', content: [{ type: 'text', text: line }] }));
      site.editor?.chain().focus().insertContent(paragraphs).run();
    },
  });

  function setEditor(next) {
    site.editor = next;
    given.onEditor?.(site.editor);
    site.drawBubble();
    site.drawHandle();
    drawHelp();
  }

  Object.assign(site, {
    given, wrap, host, handle, grip, blockMenu, bubble, guildId, pageId, initialContent,
    user, catalog, pages, canManageAssets, setEditor,
  });
  addCollaboration(site);
  addElements(site);
  addBlockHandle(site);
  addFloatingBar(site);

  if (collaborative) site.startCollab();
  else site.startSolo();

  return {
    elementItems: site.elementItems,
    runElement: site.runElement,
    configureFirst: site.configureFirst,
    get editor() {
      return site.editor;
    },
    /** Read-only: an agent holds the site. */
    setReadOnly(locked) {
      site.readOnly = locked;
      canvas.classList.toggle('is-readonly', site.readOnly);
      site.editor?.setEditable(!site.readOnly);
      site.drawHandle();
      drawHelp();
    },
    /** The width the canvas previews: `desktop` or `mobile`. */
    setDevice(device) {
      canvas.classList.toggle('is-mobile', device === 'mobile');
    },
    destroy() {
      site.destroyed = true;
      site.editor?.destroy();
      site.editor = null;
      site.teardownCollab();
      fonts.remove();
    },
  };
}
