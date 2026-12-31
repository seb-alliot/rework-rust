import { describe, expect, test } from 'bun:test';
import { PermissionFlagsBits, PermissionsBitField } from 'discord.js';
import { dangerousIn } from '../../services/moderation/dangerousPermissions.js';

describe('dangerousIn', () => {
  test("Administrateur n'implique pas les autres permissions listées", () => {
    const found = dangerousIn(new PermissionsBitField(PermissionFlagsBits.Administrator | PermissionFlagsBits.SendMessages));
    expect(found.map((p) => p.labelEn)).toEqual(['Administrator']);
  });
});
