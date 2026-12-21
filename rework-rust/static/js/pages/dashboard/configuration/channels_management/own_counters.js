// The example of name of a counter follows what it counts.
document.addEventListener('change', ({ target }) => {
  const own = target.name === 'type' && target.closest('[data-goal-example]');
  if (own) own.querySelector('[name="template"]').placeholder = target.value === 'goal' ? own.dataset.goalExample : own.dataset.nameExample;
});
