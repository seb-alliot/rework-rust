// What people say of the server.
import { Node } from 'kotbo/rich-editor';
import { siteIconSvg } from 'kotbo/site';
import { label, configure } from './node_cards.js';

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
      avatar.title = label(editor, 'testimonialAvatar');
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
      const name = field('name', label(editor, 'testimonialName'));
      const role = field('role', label(editor, 'testimonialRole'));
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
