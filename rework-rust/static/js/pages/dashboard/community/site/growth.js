// The dialog of a vote site, as `SiteVotes.svelte`: it follows the ranking site picked.
document.addEventListener('change', ({ target }) => {
  const form = target.closest('[data-vote-form]');
  if (!form || target.name !== 'provider') return;
  const { host, label, cooldown, checked, urlHint, keyLabel } = target.selectedOptions[0].dataset;
  form.querySelector('#st-vote-provider-help').textContent = checked;
  form.querySelector('#st-vote-url-help').textContent = urlHint;
  form.elements.voteUrl.placeholder = `https://${host}/…`;
  form.elements.label.placeholder = label;
  form.elements.cooldownHours.value = cooldown;
  const key = form.querySelector('[data-vote-key]');
  key.hidden = !keyLabel;
  key.querySelector('label').textContent = keyLabel;
  form.elements.verificationKey.disabled = !keyLabel;
});
