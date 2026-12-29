// Ce qu'on garde d'un salon au moment de l'archiver, pour pouvoir le remettre
// tel qu'il était : les permissions passent par la base en JSON, donc en texte.
import { describe, expect, test } from 'bun:test';
import {
  serializeOverwrites,
} from '../../services/analytics/channelArchiveSnapshot.js';

const ROLE = 0;
const MEMBER = 1;

describe('permissions figées à l\'archivage', () => {
  test('les permissions du salon passent en texte, sans rien perdre', () => {
    const cache = [
      { id: 'everyone', type: ROLE, allow: { bitfield: 0n }, deny: { bitfield: 2048n } },
      { id: 'membre-1', type: MEMBER, allow: { bitfield: 1n << 40n }, deny: { bitfield: 0n } },
    ];

    expect(serializeOverwrites(cache)).toEqual([
      { id: 'everyone', type: ROLE, allow: '0', deny: '2048' },
      { id: 'membre-1', type: MEMBER, allow: '1099511627776', deny: '0' },
    ]);
  });

});

