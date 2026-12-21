// Discord's links to images expire: one that no longer opens is hidden.
const hide = (image) => {
  if (image.matches?.('img[data-hidden-if-broken]')) image.hidden = true;
};

document.addEventListener('error', ({ target }) => hide(target), { capture: true });
// Those that failed before this script ran.
for (const image of document.images) if (image.complete && image.src && !image.naturalWidth) hide(image);
