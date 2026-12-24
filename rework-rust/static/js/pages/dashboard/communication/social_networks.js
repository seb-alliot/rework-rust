// What to follow on Hugging Face: the example goes with the kind picked, as in
// `SocialNetworks.svelte`. An account isn't written as a repository.
//   <input data-example="…" data-example-author="…">
document.addEventListener('change', ({ target }) => {
  if (!target.matches('input[name="kind"]')) return;
  const field = target.form.querySelector('[data-example-author]');
  if (field) field.placeholder = target.value === 'AUTHOR' ? field.dataset.exampleAuthor : field.dataset.example;
});
