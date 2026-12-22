// The dialogs of the growth tab, as `SiteVotes.svelte` and `SiteForum.svelte`:
// a vote site follows the ranking site picked, a category of the forum asks
// for a channel only when it mirrors one.
const voteForm = document.querySelector('[data-vote-form]');
const categoryForm = document.querySelector('[data-category-form]');

if (voteForm) {
  const provider = voteForm.elements.provider;
  provider?.addEventListener('change', () => {
    const { host, label, cooldown, checked, urlHint, keyLabel } = provider.selectedOptions[0].dataset;
    voteForm.querySelector('#st-vote-provider-help').textContent = checked;
    voteForm.querySelector('#st-vote-url-help').textContent = urlHint;
    voteForm.elements.voteUrl.placeholder = `https://${host}/…`;
    voteForm.elements.label.placeholder = label;
    voteForm.elements.cooldownHours.value = cooldown;
    const key = voteForm.querySelector('[data-vote-key]');
    key.hidden = !keyLabel;
    key.querySelector('label').textContent = keyLabel;
    voteForm.elements.verificationKey.disabled = !keyLabel;
  });

  // The texts go without the blanks around them; an empty name or key isn't sent.
  voteForm.addEventListener('kotbo:write', ({ detail }) => {
    for (const body of detail.bodies) {
      body.voteUrl = body.voteUrl.trim();
      for (const name of ['label', 'verificationKey']) {
        const value = body[name]?.trim();
        if (value) body[name] = value;
        else delete body[name];
      }
    }
  });
}

if (categoryForm) {
  const channel = categoryForm.elements.channelId;
  const { says, saysMirror } = categoryForm.dataset;
  categoryForm.addEventListener('change', ({ target }) => {
    if (target.name !== 'mode') return;
    const isMirror = target.value === 'MIRROR';
    categoryForm.querySelector('[data-mirror-only]').hidden = !isMirror;
    channel.disabled = !isMirror;
    // A new mirror starts by taking the recent threads of its channel.
    categoryForm.dataset.says = isMirror && saysMirror ? saysMirror : says;
  });

  // A category of the site alone has no channel.
  categoryForm.addEventListener('kotbo:write', ({ detail }) => {
    for (const body of detail.bodies) if (body.mode !== 'MIRROR') body.channelId = null;
  });
}
