// What a node shows in the editor, and how it opens its settings.
import { Extension } from 'kotbo/rich-editor';
import { siteIconSvg } from 'kotbo/site';

export const SiteNodesBridge = Extension.create({
  name: 'siteNodes',
  addOptions() {
    return { labels: {}, describeModule: null };
  },
  // Given from the start: the nodes of the page are drawn as the editor is created.
  addStorage() {
    return { onConfigure: null, describeModule: this.options.describeModule, labels: this.options.labels };
  },
});
export function label(editor, key, fallback = '') {
  return editor.storage.siteNodes?.labels[key] ?? fallback;
}
export function configure(editor, type, getPos, attrs) {
  const pos = getPos();
  if (typeof pos === 'number')
    editor.storage.siteNodes?.onConfigure?.({ type, pos, attrs });
}
export function atomCard(editor, opts) {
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
  button.textContent = label(editor, 'configure');
  button.addEventListener('mousedown', (event) => event.preventDefault());
  button.addEventListener('click', (event) => {
    event.preventDefault();
    opts.onConfigure();
  });
  card.append(icon, body, button);
  return card;
}
export function settingsHandle(editor, title, onClick) {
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
