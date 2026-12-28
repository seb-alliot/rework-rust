// The bar over the selected text: formats, colors, links and tables.
import { SITE_HIGHLIGHT_COLORS, sanitizeSiteHref } from 'kotbo/site';
import { h, icon } from '../dom.js';
import { toast } from '../notices.js';
import { m } from '../texts.js';

const pageHref = (page) => (page.kind === 'WIKI' ? `/~/wiki/${page.slug}` : page.kind === 'BLOG' ? `/~/blog/${page.slug}` : `/~/${page.slug}`);

export function addFloatingBar(site) {
  // ─── The floating bar ──────────────────────────────────────────────────────

  const run = (command) => () => command(site.editor?.chain().focus())?.run();
  const tool = (key, title, content, onclick) => h('button', { class: 'site-bubble-btn', type: 'button', title, 'data-tool': key, onclick }, content);
  const marked = (tag, letter) => h(tag, {}, letter);

  const linkSelect = h('select', { class: 'site-bubble-select', 'aria-label': m.ste_link_page(), onchange: ({ currentTarget }) => {
    site.linkPage = currentTarget.value;
    drawBubble();
  } }, h('option', { value: '' }, m.ste_link_url()), site.pages.map((page) => h('option', { value: pageHref(page) }, page.title)));
  const linkInput = h('input', { class: 'site-bubble-input', type: 'text', placeholder: 'https://', 'aria-label': m.ste_link_url(), oninput: ({ currentTarget }) => (site.linkValue = currentTarget.value) });
  const linkForm = h('form', { class: 'site-bubble-link', hidden: true, onsubmit: (event) => {
    event.preventDefault();
    applyLink();
  } },
  linkSelect,
  linkInput,
  h('button', { class: 'site-bubble-btn', type: 'submit' }, m.ste_link_apply()),
  h('button', { class: 'site-bubble-btn', type: 'button', 'aria-label': m.common_close(), onclick: () => {
    site.linkOpen = false;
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
  site.bubble.replaceChildren(linkForm, tools);

  function press(element, isOn) {
    element.classList.toggle('is-on', isOn);
    element.setAttribute('aria-pressed', String(isOn));
  }

  function drawBubble() {
    linkForm.hidden = !site.editor || !site.linkOpen;
    tools.hidden = !site.editor || site.linkOpen;
    linkInput.hidden = Boolean(site.linkPage);
    if (!site.editor) return;
    const active = {
      bold: site.editor.isActive('bold'),
      italic: site.editor.isActive('italic'),
      underline: site.editor.isActive('underline'),
      strike: site.editor.isActive('strike'),
      code: site.editor.isActive('code'),
      link: site.editor.isActive('link'),
      sub: site.editor.isActive('subscript'),
      sup: site.editor.isActive('superscript'),
    };
    const align = ['center', 'right', 'justify'].find((each) => site.editor.isActive({ textAlign: each })) ?? 'left';
    const highlight = SITE_HIGHLIGHT_COLORS.find((color) => site.editor.isActive('highlight', { color })) ?? null;
    for (const each of tools.querySelectorAll('[data-tool]')) if (each.dataset.tool) press(each, active[each.dataset.tool]);
    for (const each of tools.querySelectorAll('[data-highlight]')) press(each, each.dataset.highlight === highlight);
    for (const each of tools.querySelectorAll('[data-align]')) press(each, each.dataset.align === align);
    tableTools.hidden = !site.editor.isActive('table');
  }

  function openLink() {
    site.linkValue = site.editor?.getAttributes('link').href ?? '';
    site.linkPage = '';
    linkInput.value = site.linkValue;
    linkSelect.value = '';
    site.linkOpen = true;
    drawBubble();
    linkInput.focus();
  }

  function applyLink() {
    if (!site.editor) return;
    const href = (site.linkPage || site.linkValue).trim();
    if (!href) {
      site.editor.chain().focus().extendMarkRange('link').unsetLink().run();
    } else if (sanitizeSiteHref(href)) {
      site.editor.chain().focus().extendMarkRange('link').setLink({ href }).run();
    } else {
      toast.error(m.ste_link_invalid());
      return;
    }
    site.linkOpen = false;
    drawBubble();
  }

  Object.assign(site, { drawBubble });
}
