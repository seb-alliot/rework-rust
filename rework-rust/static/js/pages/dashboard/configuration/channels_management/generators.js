// A voice channel makes others for one generator only: the bot would leave the second
// out. Counts too what each one shows its own way.
const form = document.querySelector('form:has([name="tempVoiceChannelId"])');
const pickers = () => [...form.querySelectorAll('[name="tempVoiceChannelId"], [data-item="tempVoiceGenerators"] [name="channelId"]')];

function update() {
  const all = pickers();
  for (const picker of all) {
    const taken = new Set(all.filter((other) => other !== picker).map(({ value }) => value));
    for (const option of picker.options) option.disabled = Boolean(option.value) && option.value !== picker.value && taken.has(option.value);
  }
  for (const badge of form.querySelectorAll('[data-own-panel]')) {
    const own = [...badge.closest('[data-item]').querySelectorAll('[data-own-panels] select')].filter(({ value }) => value).length;
    badge.textContent = own ? badge.dataset.some.replace('{count}', own) : badge.dataset.none;
    badge.classList.toggle('badge--primary', own > 0);
    badge.classList.toggle('badge--neutral', !own);
  }
}

form.addEventListener('change', update);
// A row was added or removed.
form.addEventListener('input', update);
update();
