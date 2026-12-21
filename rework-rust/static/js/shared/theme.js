// The theme picked in the dashboard, dark without one. Same light presets as
// its `theme.svelte.ts`.
(() => {
  const LIGHT = ['light', 'lavender', 'ocean'];
  let light = false;
  try {
    const theme = localStorage.getItem('kotbo_theme') || 'dark';
    light = theme === 'custom'
      ? JSON.parse(localStorage.getItem('kotbo_custom_theme') || '{}').mode === 'light'
      : LIGHT.includes(theme);
  } catch {
    // Storage refused or damaged: the default theme.
  }
  document.documentElement.classList.toggle('dark', !light);
})();
