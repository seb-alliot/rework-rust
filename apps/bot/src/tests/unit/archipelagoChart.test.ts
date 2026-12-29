import { describe, expect, test } from 'bun:test';
import { loadImage } from '@napi-rs/canvas';
import { parseChartArea } from '@kotbo/shared';
import { renderChartImage, renderSouvenirImage, type ChartInput } from '../../services/features/archipelago/archipelagoChart.js';
import { generateSea } from '../../services/features/archipelago/archipelagoMap.js';

const sea = generateSea(11, 'SMALL');
const lair = sea.lairs[0]!;
const lighthouse = sea.islands.find((island) => island.type === 'LIGHTHOUSE')!;
const input = (over: Partial<ChartInput> = {}): ChartInput => ({
  sea,
  discovered: new Set(sea.cells.keys()),
  lit: new Set([lighthouse.id]),
  looted: new Set(),
  krakens: [{ lair, left: 9, total: 15 }],
  scene: { stage: 0, feast: null },
  ...over,
});

describe('images de la mer', () => {
  test('le souvenir se dessine, et montre la ville telle qu elle a fini', async () => {
    const souvenir = (stage: number) => renderSouvenirImage({
      ...input({ scene: { stage, feast: null } }), title: 'Mer', facts: ['Explorée à 100 %'], rankingTitle: 'Explorateurs', ranking: [{ name: 'Léa', score: '40' }],
    });
    expect((await souvenir(0)).equals(await souvenir(3))).toBe(false);
  });

  test('un détail a les proportions de la carte entière', async () => {
    const whole = await loadImage(await renderChartImage(input()));
    const detail = await loadImage(await renderChartImage(input(), { x: 0.4, y: 0.4, zoom: 4 }));
    expect(Math.abs(whole.width / whole.height - detail.width / detail.height)).toBeLessThan(0.01);
  });

  test('une zone illisible ou hors de la carte est refusée', () => {
    expect(parseChartArea('0.25,0.5,2')).toEqual({ x: 0.25, y: 0.5, zoom: 2 });
    for (const value of [undefined, '', '0,0', 'a,0,2', '0,0,0.5', '0,0,100', '0.9,0,2', '-0.1,0,2', '0,0,NaN']) expect(parseChartArea(value)).toBeNull();
  });
});
