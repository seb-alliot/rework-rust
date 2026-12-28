// The sections of a page, their columns and the grids.
import { Extension, Node } from 'kotbo/rich-editor';
import { Plugin, PluginKey } from 'kotbo/rich-editor';
import { Decoration, DecorationSet } from 'kotbo/rich-editor';
import { SITE_SECTION_DEFAULTS, siteIconSvg, siteSectionPresentation } from 'kotbo/site';
import { label, configure } from './node_cards.js';

export const Grid = Node.create({
  name: 'grid',
  group: 'block',
  content: 'gridCell+',
  isolating: true,
  addAttributes() {
    return { columns: { default: 2 } };
  },
  parseHTML() {
    return [{ tag: 'div[data-grid]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return ['div', { 'data-grid': '', class: `bento cols-${HTMLAttributes.columns}` }, 0];
  },
});
export const GridCell = Node.create({
  name: 'gridCell',
  content: 'block+',
  isolating: true,
  addAttributes() {
    return { span: { default: 1 }, rowSpan: { default: 1 }, surface: { default: true } };
  },
  parseHTML() {
    return [{ tag: 'div[data-grid-cell]' }];
  },
  renderHTML({ HTMLAttributes }) {
    const classes = ['cell', `span-${HTMLAttributes.span}`];
    if (Number(HTMLAttributes.rowSpan) > 1)
      classes.push(`rows-${HTMLAttributes.rowSpan}`);
    if (HTMLAttributes.surface !== false)
      classes.push('surface');
    return ['div', { 'data-grid-cell': '', class: classes.join(' ') }, 0];
  },
  addNodeView() {
    return ({ node, editor, getPos }) => {
      const dom = document.createElement('div');
      const apply = (attrs) => {
        dom.className = ['cell', `span-${attrs.span}`, Number(attrs.rowSpan) > 1 ? `rows-${attrs.rowSpan}` : '', attrs.surface !== false ? 'surface' : '', 'site-cell'].filter(Boolean).join(' ');
      };
      apply(node.attrs);
      const handle = document.createElement('button');
      handle.type = 'button';
      handle.className = 'site-cell-handle';
      handle.contentEditable = 'false';
      handle.textContent = '⋯';
      handle.title = label(editor, 'cellSettings');
      handle.addEventListener('mousedown', (event) => event.preventDefault());
      handle.addEventListener('click', () => configure(editor, 'gridCell', getPos, node.attrs));
      const content = document.createElement('div');
      content.className = 'site-cell-content';
      dom.append(handle, content);
      return {
        dom,
        contentDOM: content,
        update(updated) {
          if (updated.type.name !== 'gridCell')
            return false;
          apply(updated.attrs);
          node = updated;
          return true;
        },
      };
    };
  },
});
export const SiteDocumentNode = Node.create({
  name: 'doc',
  topNode: true,
  content: 'section+',
});
const activeSectionKey = new PluginKey('activeSection');
export const ActiveSection = Extension.create({
  name: 'activeSection',
  addProseMirrorPlugins() {
    return [
      new Plugin({
        key: activeSectionKey,
        props: {
          decorations(state) {
            const $pos = state.doc.resolve(state.selection.from);
            const pos = $pos.depth >= 1 ? $pos.before(1) : $pos.pos;
            const node = $pos.depth >= 1 ? $pos.node(1) : $pos.nodeAfter;
            if (!node || node.type.name !== 'section')
              return null;
            return DecorationSet.create(state.doc, [Decoration.node(pos, pos + node.nodeSize, {}, { active: true })]);
          },
        },
      }),
    ];
  },
});
const isActive = (decorations) => decorations.some((d) => d.spec.active);
const SECTION_TOOLS = [
  ['drag', 'grip', 'sectionDrag'],
  ['up', 'arrow-up', 'sectionUp'],
  ['down', 'arrow-down', 'sectionDown'],
  ['settings', 'sliders', 'sectionSettings'],
  ['duplicate', 'copy', 'sectionDuplicate'],
  ['delete', 'trash', 'sectionDelete'],
];
export const Section = Node.create({
  name: 'section',
  content: 'column+',
  isolating: true,
  draggable: true,
  addAttributes() {
    return Object.fromEntries(Object.entries(SITE_SECTION_DEFAULTS).map(([key, value]) => [key, { default: value }]));
  },
  parseHTML() {
    return [{ tag: 'div[data-section]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return ['div', { 'data-section': '', class: siteSectionPresentation(HTMLAttributes).className }, ['div', { class: `sect-cols layout-${HTMLAttributes.layout}` }, 0]];
  },
  addNodeView() {
    return ({ node, editor, getPos, decorations }) => {
      let active = isActive(decorations);
      const dom = document.createElement('div');
      const inner = document.createElement('div');
      inner.className = 'sect-inner';
      const cols = document.createElement('div');
      inner.append(cols);
      const bar = document.createElement('div');
      bar.className = 'site-sect-bar';
      bar.contentEditable = 'false';
      for (const [action, icon, key] of SECTION_TOOLS) {
        const button = document.createElement('button');
        button.type = 'button';
        button.className = `site-sect-tool site-sect-${action}`;
        button.innerHTML = siteIconSvg(icon, 16);
        button.title = label(editor, key);
        button.setAttribute('aria-label', button.title);
        if (action === 'drag') {
          button.draggable = true;
          button.addEventListener('dragstart', (event) => {
            const pos = getPos();
            if (typeof pos === 'number')
              editor.storage.siteNodes.onSectionDrag?.(pos, event);
          });
        }
        else {
          button.addEventListener('mousedown', (event) => event.preventDefault());
          button.addEventListener('click', () => {
            const pos = getPos();
            if (typeof pos === 'number')
              editor.storage.siteNodes.onSectionAction?.(action, pos);
          });
        }
        bar.append(button);
      }
      const apply = (attrs) => {
        const look = siteSectionPresentation(attrs);
        dom.className = `${look.className} site-sect${active ? ' is-active' : ''}`;
        dom.style.cssText = look.style;
        cols.className = `sect-cols layout-${attrs.layout}`;
        dom.dataset.anchor = look.anchor ?? '';
      };
      apply(node.attrs);
      dom.append(bar, inner);
      return {
        dom,
        contentDOM: cols,
        update(updated, updatedDecorations) {
          if (updated.type.name !== 'section')
            return false;
          active = isActive(updatedDecorations);
          apply(updated.attrs);
          node = updated;
          return true;
        },
        stopEvent: (event) => bar.contains(event.target),
        ignoreMutation: (mutation) => bar.contains(mutation.target) || (mutation.type === 'attributes' && (mutation.target === dom || mutation.target === cols)),
      };
    };
  },
});
export const Column = Node.create({
  name: 'column',
  content: 'block+',
  isolating: true,
  parseHTML() {
    return [{ tag: 'div[data-column]' }];
  },
  renderHTML() {
    return ['div', { 'data-column': '', class: 'sect-col' }, 0];
  },
});
