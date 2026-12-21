// How the state of a channel is drawn, from the picked layout, colors and components: only
// a grid of three takes no image, and then the older components have no color to give.
const look = document.querySelector('[data-panel-look]');
const picked = (name) => look.querySelector(`[name="tempVoiceModPermissions.${name}"]:checked`)?.value;

function update() {
  const isGrid = picked('stateLayout') === 'GRID3';
  const isOld = picked('panelComponents') === 'V1';
  const isNative = isGrid && (isOld || picked('stateColors') === 'NEUTRAL');
  const hasNoColor = isGrid && isOld;
  const shown = { native: isNative, image: !isNative, 'colors-used': !hasNoColor, 'colors-unused': hasNoColor };
  for (const [name, isShown] of Object.entries(shown)) look.querySelector(`[data-look="${name}"]`).hidden = !isShown;
  // Still sent, as the picked one stays saved.
  look.querySelector('[data-look="colors"]').inert = hasNoColor;
}

look.addEventListener('change', update);
update();
