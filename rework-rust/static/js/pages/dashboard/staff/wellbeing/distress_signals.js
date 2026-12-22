// `components/wellbeing/distress_signals.html`: a signal set aside leaves the
// list, which goes with its last one.
const signals = document.getElementById('wb-signals');

signals.addEventListener('kotbo:written', ({ target }) => {
  target.closest('[data-signal]').remove();
  const left = signals.querySelectorAll('[data-signal]').length;
  if (!left) return void signals.remove();
  signals.querySelector('h2 span').textContent = signals.dataset.title.replace('{count}', left);
});
