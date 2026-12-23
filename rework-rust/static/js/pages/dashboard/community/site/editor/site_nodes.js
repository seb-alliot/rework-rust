// The nodes and marks of a site page, for TipTap. Their names and attributes
// are those the server accepts: the editor writes nothing the server would
// drop (`siteNodes.ts` of the Svelte dashboard, types removed).
import { Extension, Mark, Node, mergeAttributes } from 'kotbo/rich-editor';
import { Plugin, PluginKey } from 'kotbo/rich-editor';
import { Decoration, DecorationSet } from 'kotbo/rich-editor';
import { TextAlign } from 'kotbo/rich-editor';
import { SITE_CALLOUT_VARIANTS, SITE_HIGHLIGHT_COLORS, SITE_IMAGE_WIDTHS, SITE_SECTION_DEFAULTS, sanitizeSiteHref, siteIconSvg, siteSectionPresentation } from 'kotbo/site';
const CALLOUT_ICONS = { info: 'info', success: 'circle-check', warning: 'alert', danger: 'octagon', note: 'note' };
export const SiteNodesBridge = Extension.create({
  name: 'siteNodes',
  addStorage() {
    return { onConfigure: null, describeModule: null, labels: {} };
  },
});
function label(editor, key, fallback) {
  return editor.storage.siteNodes?.labels[key] ?? fallback;
}
function configure(editor, type, getPos, attrs) {
  const pos = getPos();
  if (typeof pos === 'number')
    editor.storage.siteNodes?.onConfigure?.({ type, pos, attrs });
}
function atomCard(editor, opts) {
  const card = document.createElement('div');
  card.className = 'site-atom';
  card.contentEditable = 'false';
  const icon = document.createElement('span');
  icon.className = 'site-atom-icon';
  icon.innerHTML = siteIconSvg(opts.icon, 20);
  const body = document.createElement('div');
  body.className = 'site-atom-body';
  const title = document.createElement('p');
  title.className = 'site-atom-title';
  title.textContent = opts.title;
  const summary = document.createElement('p');
  summary.className = 'site-atom-summary';
  summary.textContent = opts.summary;
  body.append(title, summary);
  if (opts.warning) {
    const warning = document.createElement('p');
    warning.className = 'site-atom-warning';
    warning.textContent = opts.warning;
    body.append(warning);
  }
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'site-atom-button';
  button.textContent = label(editor, 'configure', 'Configurer');
  button.addEventListener('mousedown', (event) => event.preventDefault());
  button.addEventListener('click', (event) => {
    event.preventDefault();
    opts.onConfigure();
  });
  card.append(icon, body, button);
  return card;
}
export const ModuleNode = Node.create({
  name: 'module',
  group: 'block',
  atom: true,
  draggable: true,
  selectable: true,
  addAttributes() {
    return {
      module: { default: 'staff' },
      config: { default: {} },
    };
  },
  parseHTML() {
    return [{ tag: 'div[data-site-module]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return ['div', mergeAttributes({ 'data-site-module': HTMLAttributes.module })];
  },
  addNodeView() {
    return ({ node, editor, getPos }) => {
      const render = (attrs) => {
        const description = editor.storage.siteNodes?.describeModule?.(String(attrs.module), (attrs.config ?? {})) ?? {
          label: String(attrs.module),
          summary: '',
          icon: 'puzzle',
          available: true,
        };
        return atomCard(editor, {
          icon: description.icon,
          title: description.label,
          summary: description.summary,
          warning: description.available ? undefined : label(editor, 'moduleOff', 'Module éteint : ce bloc ne s’affiche pas sur le site.'),
          onConfigure: () => configure(editor, 'module', getPos, attrs),
        });
      };
      let dom = render(node.attrs);
      return {
        dom,
        update(updated) {
          if (updated.type.name !== 'module')
            return false;
          const next = render(updated.attrs);
          dom.replaceWith(next);
          dom = next;
          return true;
        },
        ignoreMutation: () => true,
      };
    };
  },
});
export const SiteImage = Node.create({
  name: 'image',
  group: 'block',
  atom: true,
  draggable: true,
  addAttributes() {
    return {
      src: { default: null },
      alt: { default: '' },
      caption: { default: '' },
      width: { default: 'wide' },
    };
  },
  parseHTML() {
    return [{ tag: 'figure[data-site-image]' }, { tag: 'img[src]', getAttrs: (el) => ({ src: el.getAttribute('src'), alt: el.getAttribute('alt') ?? '' }) }];
  },
  renderHTML({ HTMLAttributes }) {
    return ['figure', { 'data-site-image': '', class: `img img-${HTMLAttributes.width}` }, ['img', { src: HTMLAttributes.src, alt: HTMLAttributes.alt }]];
  },
  addNodeView() {
    return ({ node, editor, getPos }) => {
      const figure = document.createElement('figure');
      figure.className = `img img-${node.attrs.width} site-image`;
      figure.contentEditable = 'false';
      const img = document.createElement('img');
      img.src = node.attrs.src ?? '';
      img.alt = node.attrs.alt ?? '';
      const caption = document.createElement('input');
      caption.className = 'site-image-caption';
      caption.placeholder = label(editor, 'caption', 'Légende (facultatif)');
      caption.value = node.attrs.caption ?? '';
      caption.addEventListener('change', () => {
        const pos = getPos();
        if (typeof pos === 'number')
          editor.chain().command(({ tr }) => {
            tr.setNodeAttribute(pos, 'caption', caption.value.slice(0, 300));
            return true;
          }).run();
      });
      caption.addEventListener('keydown', (event) => event.stopPropagation());
      const toolbar = document.createElement('div');
      toolbar.className = 'site-image-toolbar';
      for (const width of SITE_IMAGE_WIDTHS) {
        const b = document.createElement('button');
        b.type = 'button';
        b.textContent = label(editor, `width_${width}`, width);
        b.className = node.attrs.width === width ? 'is-active' : '';
        b.addEventListener('mousedown', (event) => event.preventDefault());
        b.addEventListener('click', () => {
          const pos = getPos();
          if (typeof pos === 'number')
            editor.chain().command(({ tr }) => {
              tr.setNodeAttribute(pos, 'width', width);
              return true;
            }).run();
        });
        toolbar.append(b);
      }
      const alt = document.createElement('button');
      alt.type = 'button';
      alt.textContent = label(editor, 'altText', 'Texte alternatif');
      alt.addEventListener('mousedown', (event) => event.preventDefault());
      alt.addEventListener('click', () => configure(editor, 'image', getPos, node.attrs));
      toolbar.append(alt);
      figure.append(toolbar, img, caption);
      return {
        dom: figure,
        update(updated) {
          if (updated.type.name !== 'image')
            return false;
          figure.className = `img img-${updated.attrs.width} site-image`;
          img.src = updated.attrs.src ?? '';
          img.alt = updated.attrs.alt ?? '';
          if (document.activeElement !== caption)
            caption.value = updated.attrs.caption ?? '';
          toolbar.querySelectorAll('button').forEach((b, i) => {
            if (i < SITE_IMAGE_WIDTHS.length)
              b.className = SITE_IMAGE_WIDTHS[i] === updated.attrs.width ? 'is-active' : '';
          });
          return true;
        },
        stopEvent: (event) => event.target === caption,
        ignoreMutation: () => true,
      };
    };
  },
});
export const Callout = Node.create({
  name: 'callout',
  group: 'block',
  content: 'block+',
  defining: true,
  addAttributes() {
    return { variant: { default: 'info' }, icon: { default: '' } };
  },
  parseHTML() {
    return [{ tag: 'aside[data-callout]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return ['aside', { 'data-callout': '', class: `callout callout-${HTMLAttributes.variant}` }, 0];
  },
  addNodeView() {
    return ({ node, editor, getPos }) => {
      const dom = document.createElement('aside');
      dom.className = `callout callout-${node.attrs.variant}`;
      const icon = document.createElement('button');
      icon.type = 'button';
      icon.className = 'callout-icon site-callout-switch';
      icon.contentEditable = 'false';
      icon.innerHTML = siteIconSvg(CALLOUT_ICONS[node.attrs.variant] ?? 'info', 18);
      icon.title = label(editor, 'calloutStyle', 'Style de l’encadré');
      icon.addEventListener('mousedown', (event) => event.preventDefault());
      icon.addEventListener('click', () => {
        const pos = getPos();
        if (typeof pos !== 'number')
          return;
        const current = SITE_CALLOUT_VARIANTS.indexOf(node.attrs.variant);
        const next = SITE_CALLOUT_VARIANTS[(current + 1) % SITE_CALLOUT_VARIANTS.length];
        editor.chain().command(({ tr }) => {
          tr.setNodeMarkup(pos, undefined, { ...node.attrs, variant: next, icon: '' });
          return true;
        }).run();
      });
      const content = document.createElement('div');
      content.className = 'callout-body';
      dom.append(icon, content);
      return { dom, contentDOM: content };
    };
  },
});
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
      handle.title = label(editor, 'cellSettings', 'Réglages de la case');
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
  ['drag', 'grip', 'sectionDrag', 'Glisser pour déplacer'],
  ['up', 'arrow-up', 'sectionUp', 'Monter'],
  ['down', 'arrow-down', 'sectionDown', 'Descendre'],
  ['settings', 'sliders', 'sectionSettings', 'Réglages de la section'],
  ['duplicate', 'copy', 'sectionDuplicate', 'Dupliquer'],
  ['delete', 'trash', 'sectionDelete', 'Supprimer'],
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
      for (const [action, icon, key, fallback] of SECTION_TOOLS) {
        const button = document.createElement('button');
        button.type = 'button';
        button.className = `site-sect-tool site-sect-${action}`;
        button.innerHTML = siteIconSvg(icon, 16);
        button.title = label(editor, key, fallback);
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
export const SiteButton = Node.create({
  name: 'button',
  group: 'block',
  atom: true,
  draggable: true,
  addAttributes() {
    return { label: { default: '' }, href: { default: '' }, variant: { default: 'primary' }, align: { default: 'left' } };
  },
  parseHTML() {
    return [{ tag: 'p[data-site-button]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return ['p', { 'data-site-button': '', class: `btn-row ta-${HTMLAttributes.align}` }, ['a', { class: `btn btn-${HTMLAttributes.variant}`, href: HTMLAttributes.href }, HTMLAttributes.label]];
  },
  addNodeView() {
    return ({ node, editor, getPos }) => {
      const dom = document.createElement('p');
      const render = (attrs) => {
        dom.className = `btn-row ta-${attrs.align} site-button`;
        dom.contentEditable = 'false';
        dom.textContent = '';
        const button = document.createElement('button');
        button.type = 'button';
        button.className = `btn btn-${attrs.variant}`;
        button.textContent = String(attrs.label || label(editor, 'buttonEmpty', 'Bouton sans texte'));
        button.title = String(attrs.href || '');
        button.addEventListener('mousedown', (event) => event.preventDefault());
        button.addEventListener('click', () => configure(editor, 'button', getPos, attrs));
        dom.append(button);
      };
      render(node.attrs);
      return {
        dom,
        update(updated) {
          if (updated.type.name !== 'button')
            return false;
          render(updated.attrs);
          return true;
        },
        ignoreMutation: () => true,
      };
    };
  },
});
export const Faq = Node.create({
  name: 'faq',
  group: 'block',
  content: 'faqItem+',
  parseHTML() {
    return [{ tag: 'div[data-faq]' }];
  },
  renderHTML() {
    return ['div', { 'data-faq': '', class: 'faq' }, 0];
  },
});
export const FaqItem = Node.create({
  name: 'faqItem',
  content: 'block+',
  defining: true,
  addAttributes() {
    return { question: { default: '' }, open: { default: false } };
  },
  parseHTML() {
    return [{ tag: 'details[data-faq-item]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return ['details', { 'data-faq-item': '', class: 'faq-item', open: 'open' }, ['summary', {}, HTMLAttributes.question], ['div', { class: 'faq-answer' }, 0]];
  },
  addNodeView() {
    return ({ node, editor, getPos }) => {
      const dom = document.createElement('div');
      dom.className = 'faq-item site-faq-item';
      const question = document.createElement('input');
      question.className = 'site-faq-question';
      question.placeholder = label(editor, 'faqQuestion', 'Question');
      question.value = node.attrs.question ?? '';
      question.addEventListener('change', () => {
        const pos = getPos();
        if (typeof pos === 'number')
          editor.chain().command(({ tr }) => {
            tr.setNodeAttribute(pos, 'question', question.value.slice(0, 300));
            return true;
          }).run();
      });
      question.addEventListener('keydown', (event) => event.stopPropagation());
      const content = document.createElement('div');
      content.className = 'faq-answer';
      dom.append(question, content);
      return {
        dom,
        contentDOM: content,
        update(updated) {
          if (updated.type.name !== 'faqItem')
            return false;
          if (document.activeElement !== question)
            question.value = updated.attrs.question ?? '';
          return true;
        },
        stopEvent: (event) => event.target === question,
        ignoreMutation: (mutation) => !content.contains(mutation.target),
      };
    };
  },
});
const SAFE_CSS_IMAGE = /^(https:\/\/|\/s\/_\/a\/)[^"'()\s\\]+$/;
function settingsHandle(editor, title, onClick) {
  const handle = document.createElement('button');
  handle.type = 'button';
  handle.className = 'site-section-handle';
  handle.contentEditable = 'false';
  handle.title = title;
  handle.setAttribute('aria-label', title);
  handle.innerHTML = siteIconSvg('palette', 16);
  handle.addEventListener('mousedown', (event) => event.preventDefault());
  handle.addEventListener('click', onClick);
  return handle;
}
export const Banner = Node.create({
  name: 'banner',
  group: 'block',
  content: 'block+',
  defining: true,
  isolating: true,
  addAttributes() {
    return { image: { default: '' }, tone: { default: 'surface' }, align: { default: 'center' }, tall: { default: false } };
  },
  parseHTML() {
    return [{ tag: 'section[data-banner]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return ['section', { 'data-banner': '', class: `sec-banner tone-${HTMLAttributes.tone}` }, ['div', { class: 'sec-banner-inner' }, 0]];
  },
  addNodeView() {
    return ({ node, editor, getPos }) => {
      const dom = document.createElement('section');
      const apply = (attrs) => {
        const image = typeof attrs.image === 'string' && SAFE_CSS_IMAGE.test(attrs.image) ? attrs.image : '';
        dom.className = ['sec-banner', `tone-${attrs.tone}`, `align-${attrs.align === 'left' ? 'left' : 'center'}`, attrs.tall ? 'is-tall' : '', image ? 'has-image' : '', 'site-section'].filter(Boolean).join(' ');
        if (image)
          dom.style.setProperty('--banner-image', `url("${image}")`);
        else
          dom.style.removeProperty('--banner-image');
      };
      apply(node.attrs);
      const handle = settingsHandle(editor, label(editor, 'sectionSettings', 'Réglages de la section'), () => configure(editor, 'banner', getPos, node.attrs));
      const content = document.createElement('div');
      content.className = 'sec-banner-inner';
      dom.append(handle, content);
      return {
        dom,
        contentDOM: content,
        update(updated) {
          if (updated.type.name !== 'banner')
            return false;
          node = updated;
          apply(updated.attrs);
          return true;
        },
        ignoreMutation: (mutation) => !content.contains(mutation.target),
      };
    };
  },
});
export const Gallery = Node.create({
  name: 'gallery',
  group: 'block',
  atom: true,
  draggable: true,
  selectable: true,
  addAttributes() {
    return { images: { default: [] }, layout: { default: 'grid' }, columns: { default: 3 } };
  },
  parseHTML() {
    return [{ tag: 'div[data-gallery]' }];
  },
  renderHTML() {
    return ['div', { 'data-gallery': '' }];
  },
  addNodeView() {
    return ({ node, editor, getPos }) => {
      const render = (attrs) => {
        const images = (Array.isArray(attrs.images) ? attrs.images : []);
        const card = atomCard(editor, {
          icon: 'layers',
          title: label(editor, 'gallery', 'Galerie'),
          summary: label(editor, 'galleryCount', '{count} image(s)').replace('{count}', String(images.length)),
          onConfigure: () => configure(editor, 'gallery', getPos, attrs),
        });
        if (images.length > 0) {
          const strip = document.createElement('div');
          strip.className = 'site-gallery-strip';
          for (const image of images.slice(0, 8)) {
            const img = document.createElement('img');
            img.src = image.src;
            img.alt = '';
            img.loading = 'lazy';
            strip.append(img);
          }
          card.querySelector('.site-atom-body')?.append(strip);
        }
        return card;
      };
      let dom = render(node.attrs);
      return {
        dom,
        update(updated) {
          if (updated.type.name !== 'gallery')
            return false;
          const next = render(updated.attrs);
          dom.replaceWith(next);
          dom = next;
          return true;
        },
        ignoreMutation: () => true,
      };
    };
  },
});
export const Testimonials = Node.create({
  name: 'testimonials',
  group: 'block',
  content: 'testimonial+',
  isolating: true,
  addAttributes() {
    return { columns: { default: 3 } };
  },
  parseHTML() {
    return [{ tag: 'div[data-testimonials]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return ['div', { 'data-testimonials': '', class: `testimonials cols-${HTMLAttributes.columns}` }, 0];
  },
});
export const Testimonial = Node.create({
  name: 'testimonial',
  content: 'block+',
  defining: true,
  isolating: true,
  addAttributes() {
    return { name: { default: '' }, role: { default: '' }, avatar: { default: '' } };
  },
  parseHTML() {
    return [{ tag: 'figure[data-testimonial]' }];
  },
  renderHTML() {
    return ['figure', { 'data-testimonial': '', class: 'testimonial' }, ['blockquote', {}, 0]];
  },
  addNodeView() {
    return ({ node, editor, getPos }) => {
      const dom = document.createElement('figure');
      dom.className = 'testimonial site-testimonial';
      const content = document.createElement('blockquote');
      const caption = document.createElement('figcaption');
      caption.contentEditable = 'false';
      const avatar = document.createElement('button');
      avatar.type = 'button';
      avatar.className = 'testimonial-avatar site-testimonial-avatar';
      avatar.title = label(editor, 'testimonialAvatar', 'Photo');
      avatar.addEventListener('mousedown', (event) => event.preventDefault());
      avatar.addEventListener('click', () => configure(editor, 'testimonial', getPos, node.attrs));
      const fields = document.createElement('span');
      const field = (key, placeholder) => {
        const input = document.createElement('input');
        input.className = `site-testimonial-${key}`;
        input.placeholder = placeholder;
        input.maxLength = 80;
        input.value = String(node.attrs[key] ?? '');
        input.addEventListener('change', () => {
          const pos = getPos();
          if (typeof pos === 'number')
            editor.chain().command(({ tr }) => {
              tr.setNodeAttribute(pos, key, input.value.slice(0, 80));
              return true;
            }).run();
        });
        input.addEventListener('keydown', (event) => event.stopPropagation());
        return input;
      };
      const name = field('name', label(editor, 'testimonialName', 'Nom'));
      const role = field('role', label(editor, 'testimonialRole', 'Rôle'));
      fields.append(name, role);
      caption.append(avatar, fields);
      const renderAvatar = (attrs) => {
        avatar.textContent = '';
        const src = typeof attrs.avatar === 'string' ? attrs.avatar : '';
        if (src) {
          const img = document.createElement('img');
          img.src = src;
          img.alt = '';
          avatar.append(img);
        }
        else {
          avatar.innerHTML = siteIconSvg('user', 20);
        }
      };
      renderAvatar(node.attrs);
      dom.append(content, caption);
      return {
        dom,
        contentDOM: content,
        update(updated) {
          if (updated.type.name !== 'testimonial')
            return false;
          node = updated;
          if (document.activeElement !== name)
            name.value = String(updated.attrs.name ?? '');
          if (document.activeElement !== role)
            role.value = String(updated.attrs.role ?? '');
          renderAvatar(updated.attrs);
          return true;
        },
        stopEvent: (event) => event.target === name || event.target === role,
        ignoreMutation: (mutation) => !content.contains(mutation.target),
      };
    };
  },
});
export const Video = Node.create({
  name: 'video',
  group: 'block',
  atom: true,
  draggable: true,
  addAttributes() {
    return { provider: { default: 'youtube' }, videoId: { default: '' }, caption: { default: '' } };
  },
  parseHTML() {
    return [{ tag: 'figure[data-site-video]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return ['figure', { 'data-site-video': '', class: 'video' }, `${HTMLAttributes.provider}:${HTMLAttributes.videoId}`];
  },
  addNodeView() {
    return ({ node, editor, getPos }) => {
      const render = (attrs) => atomCard(editor, {
        icon: 'play',
        title: label(editor, 'video', 'Vidéo'),
        summary: `${attrs.provider} · ${attrs.videoId}`,
        onConfigure: () => configure(editor, 'video', getPos, attrs),
      });
      let dom = render(node.attrs);
      return {
        dom,
        update(updated) {
          if (updated.type.name !== 'video')
            return false;
          const next = render(updated.attrs);
          dom.replaceWith(next);
          dom = next;
          return true;
        },
        ignoreMutation: () => true,
      };
    };
  },
});
export const Toc = Node.create({
  name: 'toc',
  group: 'block',
  atom: true,
  draggable: true,
  addAttributes() {
    return { maxLevel: { default: 3 } };
  },
  parseHTML() {
    return [{ tag: 'nav[data-site-toc]' }];
  },
  renderHTML() {
    return ['nav', { 'data-site-toc': '', class: 'toc' }];
  },
  addNodeView() {
    return ({ node, editor, getPos }) => ({
      dom: atomCard(editor, {
        icon: 'toc',
        title: label(editor, 'toc', 'Sommaire'),
        summary: label(editor, 'tocSummary', 'Construit à partir des titres de la page.'),
        onConfigure: () => configure(editor, 'toc', getPos, node.attrs),
      }),
      ignoreMutation: () => true,
    });
  },
});
export const SiteHighlight = Mark.create({
  name: 'highlight',
  addAttributes() {
    return { color: { default: 'accent' } };
  },
  parseHTML() {
    return [{ tag: 'mark', getAttrs: (el) => ({ color: el.dataset.color ?? 'accent' }) }];
  },
  renderHTML({ HTMLAttributes }) {
    const color = SITE_HIGHLIGHT_COLORS.includes(String(HTMLAttributes.color)) ? HTMLAttributes.color : 'accent';
    return ['mark', { 'data-color': color, class: `hl-${color}` }, 0];
  },
});
export function isAllowedSiteUri(url) {
  return sanitizeSiteHref(url) !== null;
}
export const SiteTextAlign = TextAlign.extend({
  addGlobalAttributes() {
    const { types, alignments, defaultAlignment } = this.options;
    return [
      {
        types,
        attributes: {
          textAlign: {
            default: defaultAlignment,
            parseHTML: (element) => {
              const fromClass = alignments.find((a) => element.classList.contains(`site-align-${a}`));
              const alignment = fromClass ?? element.style.textAlign;
              return alignments.includes(alignment) ? alignment : defaultAlignment;
            },
            renderHTML: (attributes) => alignments.includes(attributes.textAlign) ? { class: `site-align-${attributes.textAlign}` } : {},
          },
        },
      },
    ];
  },
});
export const COLLABORATOR_HUES = 12;
export function collaboratorColor(id) {
  let hash = 0;
  for (const ch of id)
    hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
  return `hsl(${(hash % COLLABORATOR_HUES) * (360 / COLLABORATOR_HUES)} 70% 55%)`;
}
export function collaboratorSelection(user) {
  const hue = Number(/^hsl\((\d+) /.exec(user.color ?? '')?.[1]);
  const step = 360 / COLLABORATOR_HUES;
  const index = Number.isInteger(hue / step) && hue < 360 ? hue / step : null;
  return { class: index === null ? 'collab-selection' : `collab-selection collab-hue-${index}` };
}
