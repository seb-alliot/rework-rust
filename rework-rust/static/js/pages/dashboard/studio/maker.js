// The Studio, as `Studio.svelte`: the server gives each tool, but the emojis of Discord
// stay in the page, shown when they are picked.
const catalog = document.querySelector('[data-studio-catalog]');

document.querySelector('[data-studio-tools]').addEventListener('change', ({ target }) => {
  catalog.hidden = target.value !== 'emojis';
});
