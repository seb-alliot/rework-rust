import { afterEach, beforeEach, describe, expect, test } from 'bun:test';
import { sealWellbeing, openWellbeing } from '../../services/staff/wellbeingCrypto.js';

const saved = process.env.WELLBEING_ENCRYPTION_KEY;

describe('chiffrement des dossiers de la cellule', () => {
  beforeEach(() => {
    process.env.WELLBEING_ENCRYPTION_KEY = 'cle-de-test-bien-etre';
  });
  afterEach(() => {
    if (saved === undefined) delete process.env.WELLBEING_ENCRYPTION_KEY;
    else process.env.WELLBEING_ENCRYPTION_KEY = saved;
  });

  test('le texte est stocké chiffré et se relit sur son serveur', () => {
    const sealed = sealWellbeing('100000000000000001', 'Conflit avec un membre');
    expect(sealed).not.toContain('Conflit');
    expect(openWellbeing('100000000000000001', sealed)).toBe('Conflit avec un membre');
  });

  test("un dossier recopié sur un autre serveur reste illisible", () => {
    const sealed = sealWellbeing('100000000000000001', 'secret');
    expect(openWellbeing('100000000000000002', sealed)).toBeNull();
  });

  test('un dossier écrit en clair avant le chiffrement se relit tel quel', () => {
    expect(openWellbeing('100000000000000001', 'ancien texte')).toBe('ancien texte');
  });

});

