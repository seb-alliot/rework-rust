// The blocks of text and of data: modules, callouts, buttons, questions, contents.
import { Node, mergeAttributes } from 'kotbo/rich-editor';
import { SITE_CALLOUT_VARIANTS, siteIconSvg } from 'kotbo/site';
import { label, configure, atomCard } from './node_cards.js';

const CALLOUT_ICONS = { info: 'info', success: 'circle-check', warning: 'alert', danger: 'octagon', note: 'note' };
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
          warning: description.available ? undefined : label(editor, 'moduleOff'),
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
      icon.title = label(editor, 'calloutStyle');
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
        button.textContent = String(attrs.label || label(editor, 'buttonEmpty'));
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
      question.placeholder = label(editor, 'faqQuestion');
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
        title: label(editor, 'toc'),
        summary: label(editor, 'tocSummary'),
        onConfigure: () => configure(editor, 'toc', getPos, node.attrs),
      }),
      ignoreMutation: () => true,
    });
  },
});
