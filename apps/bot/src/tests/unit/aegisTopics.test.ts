import { describe, expect, test } from 'bun:test';
import { AegisClient, parseTopicResponse } from '../../services/moderation/aegis/aegisClient.js';

describe('sujets AegisAI', () => {
  test('lit la réponse et refuse ce qui n’est pas un sujet', () => {
    expect(parseTopicResponse({ topics: [{ label: 'jeux_video', score: 0.8 }] })).toEqual(['jeux_video']);
    expect(parseTopicResponse({ topics: [] })).toEqual([]);
    expect(parseTopicResponse({ topics: [{ label: '_all', score: 1 }] })).toBeNull();
    expect(parseTopicResponse({ error: 'x' })).toBeNull();
  });

  test('une panne de /topic n’ouvre pas le circuit', async () => {
    const client = new AegisClient({ apiKey: 'k', fetchImpl: async () => new Response('', { status: 503 }) });
    for (let i = 0; i < 10; i += 1) await expect(client.topic('bonjour')).rejects.toThrow();
    expect(client.status().circuit).toBe('closed');
    expect(client.takeWindow().overloaded).toBe(0);
  });

});
