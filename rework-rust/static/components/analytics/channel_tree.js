// Salons et catégories: a category folds with its button, or all at once.
const dressed = new WeakSet();

function dress(table) {
  if (dressed.has(table)) return;
  dressed.add(table);
  const card = table.closest('.section-card') ?? document;
  const all = card.querySelector('[data-folds-all]');
  const folds = [...table.querySelectorAll('[data-folds]')];

  const fold = (button, open) => {
    button.setAttribute('aria-expanded', String(open));
    button.setAttribute('aria-label', open ? button.dataset.foldLabel : button.dataset.unfoldLabel);
    for (const row of table.querySelectorAll(`tr[data-in="${CSS.escape(button.dataset.folds)}"]`)) row.hidden = !open;
  };
  const showAll = () => {
    if (!all) return;
    const allFolded = folds.length > 0 && folds.every((button) => button.getAttribute('aria-expanded') === 'false');
    all.querySelector('[data-fold-icon]').hidden = allFolded;
    all.querySelector('[data-unfold-icon]').hidden = !allFolded;
    all.querySelector('[data-fold-text]').textContent = allFolded ? all.dataset.unfoldLabel : all.dataset.foldLabel;
  };

  for (const button of folds) {
    button.addEventListener('click', () => {
      fold(button, button.getAttribute('aria-expanded') === 'false');
      showAll();
    });
  }
  all?.addEventListener('click', () => {
    const open = folds.every((button) => button.getAttribute('aria-expanded') === 'false');
    for (const button of folds) fold(button, open);
    showAll();
  });
}

const dressAll = (within) => within.querySelectorAll('[data-channel-tree]').forEach(dress);
dressAll(document);
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));
