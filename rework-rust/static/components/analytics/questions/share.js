// What leaves the report of a question: its curve as an image, and the report sent in a
// channel by the bot. Two buttons to copy: Discord ignores the text as soon as the
// clipboard also holds an image.
import { notices } from 'kotbo/notices';
import { readOrNull } from 'kotbo/read';
import { send } from 'kotbo/send';
import { asChannels } from 'kotbo/server-channels';

const SIZE = { width: 1000, height: 160, edge: 6 };
const PAD = 16;
const HEAD = 56;
const FONT = 'system-ui, sans-serif';

/** The points of the curve, and of the one before when it is `compared`, in `SIZE`. */
export function curvesOf(chart, isCompared) {
  const { width, height, edge } = SIZE;
  const all = [...chart.values, ...(isCompared ? chart.previous : [])];
  const [low, high] = [Math.min(0, ...all), Math.max(1, ...all)];
  const points = (values) => values.map((value, index) => [
    (index / Math.max(1, values.length - 1)) * width,
    edge + (1 - (value - low) / (high - low)) * (height - 2 * edge),
  ]);
  return { ...SIZE, now: points(chart.values), before: isCompared ? points(chart.previous) : [] };
}

/** The curve shown in `body`, under its question and its large figure; null without one. */
function imageOf(body, { question, found, isCompared }) {
  const drawn = body.querySelector('svg[role="img"]');
  if (!found?.chart || !drawn) return null;
  const { width, height, now, before } = curvesOf(found.chart, isCompared);
  const canvas = document.createElement('canvas');
  // Twice as dense: Discord shows it larger than the page does.
  const scale = 2;
  canvas.width = (width + PAD * 2) * scale;
  canvas.height = (height + HEAD + PAD * 2) * scale;
  const context = canvas.getContext('2d');
  if (!context) return null;
  context.scale(scale, scale);
  const { color, backgroundColor } = getComputedStyle(body.closest('dialog'));
  context.fillStyle = backgroundColor;
  context.fillRect(0, 0, width + PAD * 2, height + HEAD + PAD * 2);
  context.fillStyle = color;
  context.textBaseline = 'top';
  context.font = `600 16px ${FONT}`;
  context.fillText(question, PAD, PAD, width);
  context.font = `13px ${FONT}`;
  context.fillText(found.headline ? `${found.headline.label} : ${found.headline.value}` : found.chart.label, PAD, PAD + 26, width);
  context.translate(PAD, PAD + HEAD);
  context.lineJoin = 'round';
  // In the order they are drawn in the page: the one before is under.
  const lines = [...drawn.querySelectorAll('polyline')];
  for (const [at, points] of [before, now].filter((each) => each.length).entries()) {
    const style = getComputedStyle(lines[at]);
    context.strokeStyle = style.stroke;
    context.lineWidth = points === now ? 3 : 2;
    context.setLineDash(points === now ? [] : [6, 5]);
    context.beginPath();
    for (const [x, y] of points) context.lineTo(x, y);
    context.stroke();
  }
  return canvas;
}

/**
 * The buttons of `dialog` that copy the image and send the report. `current`: the
 * report shown, `{ question, found, isCompared }`; `textOf`: the report as text.
 */
export function startSharing({ dialog, body, api, t, current, textOf }) {
  const copies = dialog.querySelector('[data-ask-copies-image]');
  const opens = dialog.querySelector('[data-ask-shares]');
  const panel = dialog.querySelector('[data-ask-sharing]');

  copies.addEventListener('click', async () => {
    const image = imageOf(body, current());
    if (!image) return notices.error(t('common_error'));
    // Given as a promise: Safari refuses a write that comes later.
    const png = new Promise((resolve, reject) => {
      image.toBlob((blob) => (blob ? resolve(blob) : reject(new Error('toBlob'))), 'image/png');
    });
    try {
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': png })]);
      notices.success(t('anx_ask_image_copied'));
    } catch {
      notices.error(t('common_error'));
    }
  });

  // Only for who may change the settings.
  if (opens && panel) {
    const select = panel.querySelector('select');
    const sends = panel.querySelector('button');
    const mayStillSend = () => { sends.disabled = !select.value; };
    let filled = false;
    const fill = async () => {
      if (filled) return;
      filled = true;
      const channels = (await readOrNull(`${api}/channels`))?.textChannels;
      if (!channels) {
        filled = false;
        notices.error(t('common_error'));
        return;
      }
      select.append(...channels.map(({ id, name }) => new Option(`#${name}`, id)));
      asChannels(select);
    };
    opens.addEventListener('click', () => {
      panel.hidden = !panel.hidden;
      opens.setAttribute('aria-expanded', String(!panel.hidden));
      if (!panel.hidden) fill();
    });
    select.addEventListener('change', mayStillSend);
    sends.addEventListener('click', async () => {
      const report = current();
      if (!report.found || !select.value) return;
      sends.disabled = true;
      try {
        const image = imageOf(body, report)?.toDataURL('image/png');
        await send('POST', `${api}/analytics/share`, { channelId: select.value, content: textOf(), image });
        notices.success(t('anx_ask_sent'));
        panel.hidden = true;
        opens.setAttribute('aria-expanded', 'false');
      } catch (error) {
        notices.error(error.reason || t('common_error'));
      } finally {
        mayStillSend();
      }
    });
  }

  /** What the report shown allows. */
  return () => {
    const { found } = current();
    copies.hidden = !found?.chart;
    if (opens) opens.disabled = !found;
  };
}
