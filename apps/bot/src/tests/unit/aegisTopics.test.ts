import { describe, expect, test } from 'bun:test';
import { AegisClient, parseTopicResponse } from '../../services/moderation/aegis/aegisClient.js';
import { planRange } from '../../services/moderation/aegis/aegisHistory.js';
import { TopicWindows, formatTopicBlock } from '../../services/moderation/aegis/aegisSignals.js';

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

  test('regroupe les messages en blocs de conversation', () => {
    const windows = new TopicWindows();
    const msg = (authorId: string, text: string, at: number) => ({ authorId, text, at });
    for (let i = 0; i < 7; i += 1) expect(windows.push('k', msg('u1', 'salut', i))).toEqual([]);
    expect(windows.push('k', msg('u2', 'yo', 7))[0]!.messages).toHaveLength(8);

    windows.push('k', msg('u1', 'un\nbuild', 10));
    windows.push('k', msg('u2', 'redstone', 11));
    const [idle] = windows.push('k', msg('u1', 'plus tard', 11 + 5 * 60_000 + 1));
    expect(formatTopicBlock(idle!.messages)).toBe('A: un build\nB: redstone');

    expect(windows.push('k', msg('u1', 'x'.repeat(2000), idle!.messages[0]!.at + 400_000))[0]!.messages).toHaveLength(1);
    expect(windows.sweep(Number.MAX_SAFE_INTEGER)[0]!.messages[0]!.text).toHaveLength(450);
  });

  test('planifie le rattrapage sans recompter le direct', () => {
    const now = Date.parse('2026-12-20T12:00:00Z');
    const day = 86_400_000;
    expect(planRange(null, null, now)).toEqual([now - 400 * day, now]);
    expect(planRange(null, now - 30 * day, now)).toEqual([now - 400 * day, now - 30 * day]);
    expect(planRange(now - 60_000, null, now)).toBeNull();
    expect(planRange(now - day, null, now)).toEqual([now - day, now]);
  });

});
