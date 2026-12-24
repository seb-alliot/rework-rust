// A voice channel makes others for one generator only: the bot would leave the second
// out. Counts too what each one shows its own way.
const PICKERS = '[name="tempVoiceChannelId"], [data-generator] [name="channelId"]';

function update() {
  const pickers = [...document.querySelectorAll(PICKERS)];
  for (const picker of pickers) {
    const taken = new Set(pickers.filter((other) => other !== picker).map(({ value }) => value));
    for (const option of picker.options) option.disabled = Boolean(option.value) && option.value !== picker.value && taken.has(option.value);
  }
  for (const badge of document.querySelectorAll('[data-own-panel]')) {
    const own = [...badge.closest('[data-generator]').querySelectorAll('[data-own-panels] select')].filter(({ value }) => value).length;
    badge.textContent = own ? badge.dataset.some.replace('{count}', own) : badge.dataset.none;
    badge.classList.toggle('badge--primary', own > 0);
    badge.classList.toggle('badge--neutral', !own);
  }
}

update();
// `input` too: a row was removed.
for (const type of ['change', 'input', 'kotbo:added']) document.addEventListener(type, update);
