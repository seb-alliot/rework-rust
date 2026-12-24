// The tabs of a member's file, in `form[data-orders-tabs]`: moved up or down, shown
// or not. A hidden field holds their order; the preview follows. The page may be
// drawn again by htmx.
const listIn = (form) => form?.querySelector('.management-tabs');
const current = () => listIn(document.querySelector('[data-orders-tabs]'));
const isShown = (tab) => tab.querySelector('[role="switch"]')?.checked ?? true;

function limit(list) {
  for (const tab of list.children) {
    tab.querySelector('[data-moves="up"]').disabled = !tab.previousElementSibling;
    tab.querySelector('[data-moves="down"]').disabled = !tab.nextElementSibling;
    tab.classList.toggle('is-hidden', !isShown(tab));
  }
}

function follow(list) {
  limit(list);
  const preview = document.querySelector('[data-previews-tabs]');
  for (const tab of preview ? list.children : []) {
    const shown = preview.querySelector(`[data-tab="${tab.dataset.tab}"]`);
    shown.hidden = !isShown(tab);
    preview.append(shown);
  }
}

document.addEventListener('click', (event) => {
  const button = event.target.closest('[data-orders-tabs] [data-moves]');
  if (!button) return;
  event.preventDefault();
  const list = listIn(button.form);
  const tab = button.closest('[data-tab]');
  if (button.dataset.moves === 'up') tab.previousElementSibling.before(tab);
  else tab.nextElementSibling.after(tab);
  button.form.elements.tab_order.value = [...list.children].map((one) => one.dataset.tab).join(',');
  follow(list);
  // At either end, the button that was used is off.
  (button.disabled ? tab.querySelector('[data-moves]:enabled') : button).focus();
});
document.addEventListener('change', ({ target }) => {
  if (target.name === 'shown_tabs') follow(listIn(target.form));
});

const start = () => {
  const list = current();
  if (list) follow(list);
};
document.addEventListener('kotbo:added', start);
start();
