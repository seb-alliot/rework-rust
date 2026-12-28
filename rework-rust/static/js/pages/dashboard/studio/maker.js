// The Studio, as `Studio.svelte`: the server gives each tool, but the emojis of Discord
// stay in the page, shown when they are picked.
import { onPage } from 'kotbo/page';

onPage('[data-studio-tools]', (tools) => {
  const catalog = document.querySelector('[data-studio-catalog]');
  tools.addEventListener('change', ({ target }) => {
    catalog.hidden = target.value !== 'emojis';
  });
});
