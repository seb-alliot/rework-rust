// The board of a tournament as an image: `[data-exports-board]` saves the drawing
// `.tournament-board`. What holds the button gives its `data-file-name` and, in
// `data-board`, the address that shows the board when another tab does.
// `kotbo:image-failed` is sent to the document when it can't be made.
import { show } from 'kotbo/live-parts';

const safeName = (name) => name.replace(/[^\p{L}\p{N} _-]+/gu, '').trim() || 'tournoi';

/** In PNG, twice as large to stay sharp, less when a canvas wouldn't take it. */
async function exportBoard({ board: address, fileName }) {
  if (!document.querySelector('.tournament-board')) await show(address, { isAsked: false });
  const board = document.querySelector('.tournament-board');
  if (!board) throw new Error('board');
  const width = Number(board.getAttribute('width'));
  const height = Number(board.getAttribute('height'));
  const image = new Image();
  await new Promise((resolve, reject) => {
    image.onload = resolve;
    image.onerror = reject;
    // As `data:`, the only one the page's policy lets an image be read from.
    image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(new XMLSerializer().serializeToString(board))}`;
  });
  const scale = Math.min(2, 16000 / Math.max(width, height));
  const canvas = document.createElement('canvas');
  canvas.width = Math.ceil(width * scale);
  canvas.height = Math.ceil(height * scale);
  const drawing = canvas.getContext('2d');
  drawing.scale(scale, scale);
  drawing.drawImage(image, 0, 0);
  const file = await new Promise((resolve) => { canvas.toBlob(resolve, 'image/png'); });
  if (!file) throw new Error('png');
  const link = document.createElement('a');
  link.href = URL.createObjectURL(file);
  link.download = `${safeName(fileName)}.png`;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-exports-board]');
  if (!button) return;
  exportBoard(button.closest('[data-file-name]').dataset)
    .catch(() => document.dispatchEvent(new Event('kotbo:image-failed')));
});
