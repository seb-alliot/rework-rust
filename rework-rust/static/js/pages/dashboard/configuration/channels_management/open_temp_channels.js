// The name of an open channel, changed in its place.
function rename(channel, isRenaming) {
  const form = channel.querySelector('.open-channel__name:is(form)');
  const name = channel.querySelector('[data-shown-name]');
  form.hidden = !isRenaming;
  name.hidden = isRenaming;
  if (isRenaming) form.elements.name.select();
  else {
    form.reset();
    name.querySelector('button').focus();
  }
}

document.addEventListener('click', ({ target }) => {
  const does = target.closest('.open-channel [data-does]');
  if (does) rename(does.closest('.open-channel'), does.dataset.does === 'rename');
});
document.addEventListener('keydown', ({ key, target }) => {
  if (key === 'Escape' && target.matches('.open-channel [name="name"]')) rename(target.closest('.open-channel'), false);
});
