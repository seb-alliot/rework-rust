// The tabs of a member's file, in `form[data-orders-tabs]`: moved up or down, shown
// or not. The two hidden fields hold what is saved; the preview follows.
const form = document.querySelector('[data-orders-tabs]');
const list = form?.querySelector('.management-tabs');
const preview = document.querySelector('[data-previews-tabs]');
const isShown = (tab) => tab.querySelector('[role="switch"]')?.checked ?? true;

function limit() {
  for (const tab of list.children) {
    tab.querySelector('[data-moves="up"]').disabled = !tab.previousElementSibling;
    tab.querySelector('[data-moves="down"]').disabled = !tab.nextElementSibling;
    tab.classList.toggle('is-hidden', !isShown(tab));
  }
}

function follow() {
  limit();
  for (const tab of preview ? list.children : []) {
    const shown = preview.querySelector(`[data-tab="${tab.dataset.tab}"]`);
    shown.hidden = !isShown(tab);
    preview.append(shown);
  }
}

const write = (name, tabs) => {
  form.querySelector(`fieldset:not([hidden]) [name="${name}"]`).value = JSON.stringify(tabs.map((tab) => tab.dataset.tab));
};

list?.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-moves]');
  if (!button) return;
  const tab = button.closest('[data-tab]');
  if (button.dataset.moves === 'up') tab.previousElementSibling.before(tab);
  else tab.nextElementSibling.after(tab);
  write('tabOrder', [...list.children]);
  follow();
  // At either end, the button that was used is off.
  (button.disabled ? tab.querySelector('[data-moves]:enabled') : button).focus();
});
list?.addEventListener('change', () => {
  write('hiddenTabs', [...list.children].filter((tab) => !isShown(tab)));
  follow();
});
if (list) limit();
