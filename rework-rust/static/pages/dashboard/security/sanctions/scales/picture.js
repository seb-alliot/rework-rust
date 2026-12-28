// A scale, drawn as a picture to share.
import { saveFile } from 'kotbo/save-file';
import { fileName } from './files.js';
import { labelsIn } from './labels.js';

export function exportImage(table, say) {
  const { weightLabel, shortDuration } = labelsIn(say);
  const width = 600;
  const height = 140 + table.tiers.length * 110 + 60;
  const scale = window.devicePixelRatio || 2;
  const canvas = Object.assign(document.createElement('canvas'), { width: width * scale, height: height * scale });
  const ctx = canvas.getContext('2d');
  ctx.scale(scale, scale);
  const background = ctx.createLinearGradient(0, 0, width, height);
  background.addColorStop(0, '#0a192f');
  background.addColorStop(0.5, '#020c1b');
  background.addColorStop(1, '#001a33');
  ctx.fillStyle = background;
  ctx.fillRect(0, 0, width, height);
  for (const [x0, y0, r0, x1, y1, r1, color] of [[100, 100, 50, 200, 200, 500, '79, 70, 229, 0.25'], [width - 100, height - 100, 50, width - 200, height - 200, 400, '0, 229, 255, 0.2']]) {
    const glow = ctx.createRadialGradient(x0, y0, r0, x1, y1, r1);
    glow.addColorStop(0, `rgba(${color})`);
    glow.addColorStop(1, `rgba(${color.replace(/[\d.]+$/, '0')})`);
    ctx.fillStyle = glow;
    ctx.fillRect(0, 0, width, height);
  }
  const font = 'system-ui, -apple-system, sans-serif';
  ctx.font = `bold 32px ${font}`;
  ctx.fillStyle = '#ffffff';
  ctx.fillText(table.name, 40, 65);
  ctx.font = `900 10px ${font}`;
  ctx.fillStyle = '#00E5FF';
  ctx.fillText(say('sc_canvas_title'), 40, 95);
  ctx.strokeStyle = 'rgba(255, 255, 255, 0.08)';
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(40, 115);
  ctx.lineTo(width - 40, 115);
  ctx.stroke();
  let y = 140;
  table.tiers.forEach((tier, index) => {
    const [cardX, cardW, cardH] = [40, width - 80, 80];
    ctx.fillStyle = 'rgba(15, 23, 42, 0.6)';
    ctx.beginPath();
    ctx.roundRect(cardX, y, cardW, cardH, 16);
    ctx.fill();
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.05)';
    ctx.stroke();
    const [fill, color, stroke] = tier.action === 'WARN' ? ['rgba(245, 158, 11, 0.1)', '#fbbf24', 'rgba(245, 158, 11, 0.3)']
      : tier.action === 'TIMEOUT' ? ['rgba(59, 130, 246, 0.1)', '#60a5fa', 'rgba(59, 130, 246, 0.3)']
        : ['KICK', 'BAN', 'TEMP_BAN', 'SOFTBAN'].includes(tier.action) ? ['rgba(239, 68, 68, 0.1)', '#f87171', 'rgba(239, 68, 68, 0.3)']
          : ['rgba(79, 70, 229, 0.2)', '#818cf8', 'rgba(79, 70, 229, 0.4)'];
    ctx.fillStyle = fill;
    ctx.beginPath();
    ctx.roundRect(cardX + 20, y + 20, 40, 40, 10);
    ctx.fill();
    ctx.strokeStyle = stroke;
    ctx.stroke();
    ctx.font = `bold 16px ${font}`;
    ctx.fillStyle = color;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(`T${tier.level}`, cardX + 40, y + 40);
    ctx.textAlign = 'left';
    ctx.textBaseline = 'top';
    ctx.fillStyle = '#ffffff';
    const label = tier.action === 'WARN' ? (tier.weight === 0 ? say('fmt_type_reminder') : `${say('sc_action_warn')} (${weightLabel(tier.weight)})`)
      : tier.action === 'TIMEOUT' ? `TIMEOUT (${shortDuration(tier.durationSeconds)})`
        : tier.action === 'TEMP_BAN' ? say('sc_action_temp_ban', { d: shortDuration(tier.durationSeconds) })
          : tier.action === 'KICK' ? say('sc_action_kick') : tier.action === 'BAN' ? say('sc_action_ban') : tier.action;
    ctx.fillText(label, cardX + 80, y + 20);
    ctx.font = `13px ${font}`;
    ctx.fillStyle = 'rgba(255, 255, 255, 0.5)';
    ctx.fillText(tier.customReason || say('sc_default_reason'), cardX + 80, y + 45);
    if (index < table.tiers.length - 1) {
      ctx.strokeStyle = 'rgba(0, 229, 255, 0.3)';
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.setLineDash([4, 4]);
      ctx.moveTo(width / 2, y + cardH);
      ctx.lineTo(width / 2, y + cardH + 30);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.lineWidth = 1;
      ctx.fillStyle = 'rgba(0, 229, 255, 0.6)';
      ctx.beginPath();
      ctx.moveTo(width / 2 - 5, y + cardH + 25);
      ctx.lineTo(width / 2 + 5, y + cardH + 25);
      ctx.lineTo(width / 2, y + cardH + 30);
      ctx.fill();
    }
    y += 110;
  });
  ctx.font = `bold 11px ${font}`;
  ctx.fillStyle = 'rgba(255, 255, 255, 0.2)';
  ctx.textAlign = 'center';
  ctx.fillText(say('sc_canvas_footer'), width / 2, height - 35);
  canvas.toBlob((blob) => blob && saveFile(`${fileName(table)}.png`, blob));
}
