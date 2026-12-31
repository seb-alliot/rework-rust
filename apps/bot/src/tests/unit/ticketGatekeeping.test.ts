import { describe, expect, test } from 'bun:test';
import {
  resolveLockUntilClaim,
  resolveRequireApproval,
} from '../../services/features/ticketService.js';

const baseType = { id: 'support', label: 'Support' };

describe('resolveLockUntilClaim', () => {
  test('suit la configuration du serveur quand le type n\'a rien tranché', () => {
    expect(resolveLockUntilClaim(baseType, { ticketLockUntilClaim: true })).toBe(true);
    expect(resolveLockUntilClaim(baseType, { ticketLockUntilClaim: false })).toBe(false);
    // Serveur jamais configuré : le verrouillage doit rester inactif.
    expect(resolveLockUntilClaim(baseType, {})).toBe(false);
  });

  test('le réglage du type prime sur celui du serveur, dans les deux sens', () => {
    expect(resolveLockUntilClaim({ ...baseType, lockUntilClaim: false }, { ticketLockUntilClaim: true })).toBe(false);
    expect(resolveLockUntilClaim({ ...baseType, lockUntilClaim: true }, { ticketLockUntilClaim: false })).toBe(true);
  });

  test('« hériter » est bien distingué de « désactivé »', () => {
    expect(resolveLockUntilClaim({ ...baseType, lockUntilClaim: null }, { ticketLockUntilClaim: true })).toBe(true);
  });
});

describe('resolveRequireApproval', () => {
  test('suit la configuration du serveur par défaut', () => {
    expect(resolveRequireApproval(baseType, { ticketApprovalEnabled: true })).toBe(true);
    expect(resolveRequireApproval(baseType, {})).toBe(false);
  });

  test('un type peut exiger la validation sur un serveur qui ne la demande pas', () => {
    expect(resolveRequireApproval({ ...baseType, requireApproval: true }, { ticketApprovalEnabled: false })).toBe(true);
  });

  test('un type peut s\'en dispenser sur un serveur qui l\'impose', () => {
    expect(resolveRequireApproval({ ...baseType, requireApproval: false }, { ticketApprovalEnabled: true })).toBe(false);
  });
});
