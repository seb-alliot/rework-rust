// `<kotbo.modal closes_to="…">` opens with the page, or as htmx puts it there, and the
// address becomes `closes_to` once it is closed.
(() => {
  function open(modal) {
    const { kotboClosesTo: address } = modal.dataset;
    modal.removeAttribute('data-kotbo-closes-to');
    new MutationObserver((_, observer) => {
      if (!modal.hidden) return;
      observer.disconnect();
      history.replaceState(null, '', address);
    }).observe(modal, { attributes: true, attributeFilter: ['hidden'] });
    // Only a click on what names it opens a modal (`library/kotbo.js`).
    const opener = document.createElement('button');
    opener.type = 'button';
    opener.hidden = true;
    opener.dataset.kotboOpen = modal.id;
    document.body.append(opener);
    opener.click();
    opener.remove();
  }

  const openAll = () => document.querySelectorAll('.kotbo-modal[data-kotbo-closes-to]').forEach(open);
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', openAll);
  else openAll();
  document.addEventListener('htmx:afterSettle', openAll);
})();
