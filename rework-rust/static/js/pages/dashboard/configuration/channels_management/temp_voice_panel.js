// How the state of a channel is drawn, from the picked layout, colors and components: only
// a grid of three takes no image, and then the older components have no color to give.
const picked = (look, name) => look.querySelector(`[name="tempVoiceModPermissions.${name}"]:checked`)?.value;

function update(look) {
  const isGrid = picked(look, 'stateLayout') === 'GRID3';
  const isOld = picked(look, 'panelComponents') === 'V1';
  const isNative = isGrid && (isOld || picked(look, 'stateColors') === 'NEUTRAL');
  const hasNoColor = isGrid && isOld;
  const shown = { native: isNative, image: !isNative, 'colors-used': !hasNoColor, 'colors-unused': hasNoColor };
  for (const [name, isShown] of Object.entries(shown)) look.querySelector(`[data-look="${name}"]`).hidden = !isShown;
  // Still sent, as the picked one stays saved.
  look.querySelector('[data-look="colors"]').inert = hasNoColor;
}

document.addEventListener('change', ({ target }) => {
  const look = target.closest('[data-panel-look]');
  if (look) update(look);
});
document.querySelectorAll('[data-panel-look]').forEach((look) => update(look));
document.addEventListener('kotbo:added', ({ target }) => target.querySelectorAll('[data-panel-look]').forEach((look) => update(look)));
