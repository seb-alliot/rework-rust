// The nodes that show pictures and videos.
import { Node } from 'kotbo/rich-editor';
import { SITE_IMAGE_WIDTHS } from 'kotbo/site';
import { label, configure, atomCard, settingsHandle } from './node_cards.js';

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
      caption.placeholder = label(editor, 'caption');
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
      alt.textContent = label(editor, 'altText');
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
const SAFE_CSS_IMAGE = /^(https:\/\/|\/s\/_\/a\/)[^"'()\s\\]+$/;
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
      const handle = settingsHandle(editor, label(editor, 'sectionSettings'), () => configure(editor, 'banner', getPos, node.attrs));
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
          title: label(editor, 'gallery'),
          summary: label(editor, 'galleryCount').replace('{count}', String(images.length)),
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
        title: label(editor, 'video'),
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
