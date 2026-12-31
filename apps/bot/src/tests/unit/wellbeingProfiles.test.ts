import { describe, expect, test } from 'bun:test';
import { isSynced } from '../../services/network/networkScope';
import { openProfileNote, openWellbeing, sealProfileNote } from '../../services/staff/wellbeingCrypto';

process.env.WELLBEING_ENCRYPTION_KEY = 'cle-de-test-bien-etre';

describe('chiffrement et cloisonnement', () => {
  test("une note de fiche est chiffrée et liée à sa fiche", () => {
    const sealed = sealProfileNote('profile-1', 'Se sent isolé depuis septembre');
    expect(sealed).not.toContain('isolé');
    expect(openProfileNote({ profileId: 'profile-1', content: sealed }).content).toBe('Se sent isolé depuis septembre');
    expect(openProfileNote({ profileId: 'profile-2', content: sealed }).content).not.toBe('Se sent isolé depuis septembre');
    expect(openWellbeing('profile-1', sealed)).toBeNull();
  });

  test('les fiches restent sur leur serveur dans un réseau', () => {
    expect(isSynced('WellbeingProfile')).toBe(false);
  });
});
