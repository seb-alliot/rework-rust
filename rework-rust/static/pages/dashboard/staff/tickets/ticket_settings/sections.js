// The sections of the settings: one shown at a time, one space open at a time.
import { form, layout, root } from './shown.js';

export function labelOf(id) {
  return root.querySelector(`[data-nav-row="${id}"] .tkc-row__label`)?.textContent ?? '';
}

function showSection(id) {
  for (const section of form.querySelectorAll('[data-section]')) section.hidden = section.dataset.section !== id;
  for (const row of root.querySelectorAll('[data-nav-row]')) {
    const isActive = row.dataset.navRow === id;
    row.classList.toggle('is-active', isActive);
    const link = row.querySelector('a');
    if (isActive) link.setAttribute('aria-current', 'page');
    else link.removeAttribute('aria-current');
  }
  for (const group of root.querySelectorAll('[data-space]')) openSpace(group, Boolean(group.querySelector(`[data-nav-row="${id}"]`)) || (group.hasAttribute('data-open') && !root.querySelector(`[data-space] [data-nav-row="${id}"]`)));
  form.querySelector('[data-sheet-title]').textContent = labelOf(id);
  layout.dataset.view = 'detail';
  history.replaceState(history.state, '', `${root.dataset.tab}?section=${id}`);
}

function openSpace(group, isOpen) {
  group.toggleAttribute('data-open', isOpen);
  group.querySelector('[data-space-toggle]').setAttribute('aria-expanded', String(isOpen));
}

export function browse(event) {
  const link = event.target.closest('[data-section-link]');
  if (link) {
    event.preventDefault();
    showSection(link.dataset.sectionLink);
    return;
  }
  if (event.target.closest('[data-back]')) {
    event.preventDefault();
    layout.dataset.view = 'nav';
    history.replaceState(history.state, '', root.dataset.tab);
    return;
  }
  const toggle = event.target.closest('[data-space-toggle]');
  if (toggle) {
    const group = toggle.closest('[data-space]');
    const isOpen = !group.hasAttribute('data-open');
    // One space open at a time.
    for (const other of root.querySelectorAll('[data-space]')) openSpace(other, other === group && isOpen);
  }
}
