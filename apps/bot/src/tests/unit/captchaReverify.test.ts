import { describe, expect, test } from 'bun:test';
import { rolesToHold } from '../../services/moderation/reverifyService.js';
import { humanCount, resolvePlaceholders } from '../../utils/placeholders.js';

describe('renvoi au captcha', () => {
  test('retient les rôles du membre, pas @everyone, les rôles gérés ni le non vérifié', () => {
    const roles = [
      { id: 'guild', managed: false },
      { id: 'unverified', managed: false },
      { id: 'booster', managed: true },
      { id: 'member', managed: false },
    ];
    expect(rolesToHold(roles, 'guild', 'unverified')).toEqual(['member']);
  });
});

describe('{server.human_count}', () => {
  test('déduit les bots connus', () => {
    const members = [{ user: { bot: true } }, { user: { bot: false } }];
    const guild = { memberCount: 10, members: { cache: { filter: (f: (m: (typeof members)[number]) => boolean) => ({ size: members.filter(f).length }) } } };
    expect(humanCount(guild as never)).toBe(9);
    expect(resolvePlaceholders('{server.human_count}', { guild: guild as never })).toBe('9');
  });
});
