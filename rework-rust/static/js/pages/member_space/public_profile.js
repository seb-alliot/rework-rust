// The public profile of the member, in their space: their bio, and whether others see it.
import { read } from 'kotbo/read';
import { send } from 'kotbo/send';

export function showPublicProfile({ page, said, one, say }) {
  const profile = one('profile');
  const { bio, isPublic } = profile.elements;
  let hasNoProfile = false;

  /** What is saved is what the fields go back to. */
  function fillProfile(savedBio, isShown) {
    bio.value = bio.defaultValue = savedBio ?? '';
    isPublic.checked = isPublic.defaultChecked = isShown;
    showProfile();
  }

  function showProfile() {
    one('bio-length').textContent = bio.value.length;
    const isEdited = bio.value.trim() !== bio.defaultValue.trim() || isPublic.checked !== isPublic.defaultChecked;
    one('profile-actions').hidden = !isEdited || hasNoProfile;
    one('no-profile').hidden = !hasNoProfile;
  }

  async function load() {
    try {
      const answer = await read(`/api/public/profile/${page.dataset.user}`);
      fillProfile(answer.bio, answer.isPrivate === false);
    } catch {
      say(said.me_load_error, true);
    }
    one('profile-loading').hidden = true;
    profile.hidden = false;
  }

  profile.addEventListener('input', showProfile);
  // The fields change after the event.
  profile.addEventListener('reset', () => setTimeout(showProfile));
  profile.addEventListener('submit', async (event) => {
    event.preventDefault();
    const button = profile.querySelector('[type="submit"]');
    if (button.disabled) return;
    button.disabled = true;
    try {
      const { profile: saved } = await send('PATCH', `/api/public/profile/${page.dataset.user}`, { bio: bio.value.trim() || null, isProfilePrivate: !isPublic.checked });
      fillProfile(saved?.bio, saved?.isProfilePrivate === false);
      say(said.me_saved);
    } catch ({ status }) {
      if (status !== 404) return say(said.me_save_error, true);
      // Without a message ever written before the bot, there is no profile to write in.
      hasNoProfile = true;
      showProfile();
    } finally {
      button.disabled = false;
    }
  });

  load();
}
