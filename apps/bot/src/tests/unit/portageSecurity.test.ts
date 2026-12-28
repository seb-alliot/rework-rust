import { describe, expect, test } from 'bun:test';
import { huggingFaceTargetExists } from '../../services/integrations/huggingFaceService.js';

const hub = (body: object) => (async () => new Response(JSON.stringify(body))) as unknown as typeof fetch;

describe('failles relevées par le portage', () => {
  test('un dépôt Hugging Face privé est refusé', async () => {
    expect(await huggingFaceTargetExists('MODEL', 'org/secret', hub({ private: true }))).toBe(false);
    expect(await huggingFaceTargetExists('MODEL', 'org/ouvert', hub({ private: false }))).toBe(true);
  });

});
