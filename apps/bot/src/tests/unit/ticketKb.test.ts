import { describe, expect, it } from 'bun:test';
import { parseKbArticleInput } from '../../services/features/ticketKbService.js';

describe('validation d\'un article', () => {
  it('exige un titre et un contenu', () => {
    expect('error' in parseKbArticleInput({ title: ' ', content: 'x' })).toBe(true);
    expect('error' in parseKbArticleInput({ title: 'T', content: '' })).toBe(true);
  });

  it('borne les listes et retire les doublons', () => {
    const parsed = parseKbArticleInput({ title: 'T', content: 'C', keywords: ['a', 'a', ' b ', 5, ''], position: -3 });
    expect('data' in parsed && parsed.data).toMatchObject({ keywords: ['a', 'b'], position: 0, enabled: true });
  });

  it('une modification partielle garde le reste de l\'article', () => {
    const base = { title: 'T', content: 'C', keywords: ['k'], category: 'Aide', ticketTypeIds: ['x'], enabled: false, position: 4 };
    const parsed = parseKbArticleInput({ enabled: true }, base);
    expect('data' in parsed && parsed.data).toEqual({ ...base, enabled: true });
  });
});
