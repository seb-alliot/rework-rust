// The public profile of the member, in their space: the letters of their bio, and the
// buttons once something changed.
import { onPart } from 'kotbo/page';

onPart('.me-profile', (form) => {
  const { bio, isPublic } = form.elements;
  const actions = form.querySelector('[data-profile-actions]');

  function draw() {
    form.querySelector('[data-bio-length]').textContent = bio.value.length;
    // Without a profile to write in, there is no button.
    if (actions) actions.hidden = bio.value.trim() === bio.defaultValue.trim() && isPublic.checked === isPublic.defaultChecked;
  }

  form.addEventListener('input', draw);
  // The fields change after the event.
  form.addEventListener('reset', () => setTimeout(draw));
  draw();
});
