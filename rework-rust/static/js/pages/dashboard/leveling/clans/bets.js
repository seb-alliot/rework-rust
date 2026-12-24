// The bets of the clans: `components/clans/bets.html`.
//   [data-no-managers]   shown while no role settles the bets
//   [data-needs-engaged] nothing is owed for good: the `[data-engaged]` of its window
//                        has to be checked
document.addEventListener('change', ({ target }) => {
  if (target.name === 'betResolverRoleIds') {
    document.querySelector('[data-no-managers]').hidden = target.selectedOptions.length > 0;
  } else if (target.matches('[data-engaged]')) {
    const clears = target.closest('dialog').querySelector('[data-needs-engaged]');
    if (clears) clears.disabled = !target.checked;
  }
});
