/**
 * Un module confidentiel (cellule de suivi) décide seul de son accès : le
 * Centre de gestion ne doit ni le lister, ni lui écrire de règle, ni le
 * compter dans les droits d'un membre.
 */
import { describe, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import path from 'node:path';

const read = (relative: string) => readFileSync(path.resolve(import.meta.dir, '../..', relative), 'utf8');

describe('Centre de gestion et modules confidentiels', () => {
  test('listes, préréglages et droits calculés passent par le même filtre', () => {
    const service = read('services/core/dashboardManagementService.ts');
    expect(service.match(/withoutRestrictedModules\(/g)?.length ?? 0).toBeGreaterThanOrEqual(1);
    expect(read('api/shared/guildState.ts')).toContain('withoutRestrictedModules(');
  });
});
