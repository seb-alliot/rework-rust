import { describe, expect, it } from 'bun:test';
import { diffActivityRole } from '../../services/progression/activityRoleService.js';

describe('rôles d’activité', () => {
  const members = [
    { id: 'actif', bot: false, hasRole: false },
    { id: 'inactif', bot: false, hasRole: true },
    { id: 'robot', bot: true, hasRole: true },
  ];

  it('donne aux actifs et retire aux autres', () => {
    expect(diffActivityRole(members, new Set(['actif']), true)).toEqual({ add: ['actif'], remove: ['inactif'] });
  });

  it('ne retire rien quand les données ne couvrent pas la période', () => {
    expect(diffActivityRole(members, new Set(), false)).toEqual({ add: [], remove: [] });
  });
});
