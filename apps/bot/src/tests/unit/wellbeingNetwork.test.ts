import { describe, expect, test } from 'bun:test';
import { isSynced } from '../../services/network/networkScope';

describe('cloisonnement des données du réseau', () => {
  test('les signaux de détresse restent sur leur serveur', () => {
    // Partagés, les signaux d'un sous-serveur iraient à la cellule du principal.
    expect(isSynced('WellbeingDistressSignal')).toBe(false);
  });
});
