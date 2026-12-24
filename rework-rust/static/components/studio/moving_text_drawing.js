// A text that scrolls, as a GIF of the size of an emoji.
import { GIFEncoder, applyPalette, quantize } from 'kotbo/gif-encoder';

const SIZE = 128;
const FONT = "800 84px 'Trebuchet MS', Arial, sans-serif";

/** In from the right, out by the left, over and over. */
export function movingTextGif({ text, color, background, speed }) {
  const canvas = Object.assign(document.createElement('canvas'), { width: SIZE, height: SIZE });
  const context = canvas.getContext('2d', { willReadFrequently: true });
  context.font = FONT;
  context.textBaseline = 'middle';
  const way = SIZE + context.measureText(text).width;
  // Few enough to stay under the 256 KB of Discord.
  const frames = Math.min(60, Math.max(12, Math.round(way / speed)));
  const gif = GIFEncoder();
  for (let at = 0; at < frames; at += 1) {
    context.fillStyle = background;
    context.fillRect(0, 0, SIZE, SIZE);
    context.fillStyle = color;
    context.fillText(text, SIZE - (way * at) / frames, SIZE / 2);
    const { data } = context.getImageData(0, 0, SIZE, SIZE);
    const palette = quantize(data, 32);
    gif.writeFrame(applyPalette(data, palette), SIZE, SIZE, { palette, delay: 60 });
  }
  gif.finish();
  return gif.bytes();
}
