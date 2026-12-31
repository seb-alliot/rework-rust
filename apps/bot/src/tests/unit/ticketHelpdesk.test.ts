import { describe, expect, test } from 'bun:test';
import {
  computeSla,
  normalizePriority,
  normalizeTags,
  normalizeApprovalsRequired,
  pickAssignee,
  waitingOn,
} from '../../services/features/ticketHelpdesk.js';

const at = (iso: string) => new Date(iso);

describe('priorités et étiquettes', () => {
  test('seules les priorités connues passent', () => {
    expect(normalizePriority('URGENT')).toBe('URGENT');
    expect(normalizePriority('urgent')).toBeNull();
    expect(normalizePriority(3)).toBeNull();
  });

  test('étiquettes en minuscules, sans doublon, espaces en tirets', () => {
    expect(normalizeTags([' Remboursement ', 'remboursement', 'Bug Paiement', 7, ''])).toEqual(['remboursement', 'bug-paiement']);
    expect(normalizeTags(Array.from({ length: 20 }, (_, i) => `t${i}`))).toHaveLength(10);
  });
});

describe('tour de parole', () => {
  const ticket = (last: { member?: string; staff?: string }, status = 'OPEN') => ({
    status,
    lastMemberMessageAt: last.member ? at(last.member) : null,
    lastStaffMessageAt: last.staff ? at(last.staff) : null,
  });

  test('sans réponse du staff, la parole est au staff', () => {
    expect(waitingOn(ticket({ member: '2026-10-01T10:00:00Z' }))).toBe('staff');
  });

  test('le dernier à avoir parlé passe la main', () => {
    expect(waitingOn(ticket({ member: '2026-10-01T10:00:00Z', staff: '2026-10-01T11:00:00Z' }))).toBe('member');
    expect(waitingOn(ticket({ member: '2026-10-01T12:00:00Z', staff: '2026-10-01T11:00:00Z' }))).toBe('staff');
  });

  test('un ticket fermé n’attend personne', () => {
    expect(waitingOn(ticket({ member: '2026-10-01T12:00:00Z' }, 'CLOSED'))).toBeNull();
  });
});

describe('objectifs de service', () => {
  const sla = { firstResponseMinutes: 60, resolutionHours: 24 };
  const base = {
    status: 'OPEN',
    createdAt: at('2026-10-01T10:00:00Z'),
    firstResponseAt: null as Date | null,
    closedAt: null as Date | null,
    lastMemberMessageAt: null,
    lastStaffMessageAt: null,
  };

  test('en cours, à risque, dépassé', () => {
    expect(computeSla(base, sla, at('2026-10-01T10:20:00Z')).firstResponse?.status).toBe('running');
    expect(computeSla(base, sla, at('2026-10-01T10:50:00Z')).firstResponse?.status).toBe('at_risk');
    const late = computeSla(base, sla, at('2026-10-01T11:30:00Z'));
    expect(late.firstResponse?.status).toBe('breached');
    expect(late.worst).toBe('breached');
  });

  test('une réponse dans les temps est tenue, même lue plus tard', () => {
    const answered = { ...base, firstResponseAt: at('2026-10-01T10:30:00Z') };
    const result = computeSla(answered, sla, at('2026-10-03T00:00:00Z'));
    expect(result.firstResponse).toEqual({ status: 'met', dueAt: '2026-10-01T11:00:00.000Z', completedAt: '2026-10-01T10:30:00.000Z' });
    expect(result.resolution?.status).toBe('breached');
  });

  test('sans objectif ni pour une demande en attente, rien à mesurer', () => {
    expect(computeSla(base, { firstResponseMinutes: null, resolutionHours: null })).toEqual({ firstResponse: null, resolution: null, worst: null });
    expect(computeSla({ ...base, status: 'PENDING' }, sla).worst).toBeNull();
  });

  test('fermé sans réponse avant l’échéance : pas de dépassement inventé', () => {
    const closed = { ...base, status: 'CLOSED', closedAt: at('2026-10-01T10:30:00Z') };
    const result = computeSla(closed, sla, at('2026-10-05T00:00:00Z'));
    expect(result.firstResponse).toBeNull();
    expect(result.resolution?.status).toBe('met');
  });
});

describe('attribution automatique', () => {
  test('choisit le moins chargé', () => {
    expect(pickAssignee(['a', 'b', 'c'], new Map([['a', 3], ['b', 1], ['c', 2]]))).toBe('b');
  });

  test('un membre sans ticket compte pour zéro', () => {
    expect(pickAssignee(['a', 'b'], new Map([['a', 2]]))).toBe('b');
  });

  test('à égalité, le tirage départage parmi les ex æquo seulement', () => {
    const load = new Map([['a', 1], ['b', 1], ['c', 5]]);
    expect(pickAssignee(['a', 'b', 'c'], load, () => 0)).toBe('a');
    expect(pickAssignee(['a', 'b', 'c'], load, () => 0.99)).toBe('b');
  });

  test('personne à qui confier le ticket', () => {
    expect(pickAssignee([], new Map())).toBeNull();
  });
});

describe('validation à plusieurs', () => {
  test('le nombre d\'accords reste entre 1 et 3', () => {
    expect(normalizeApprovalsRequired(2)).toBe(2);
    expect(normalizeApprovalsRequired(0)).toBe(1);
    expect(normalizeApprovalsRequired(99)).toBe(3);
    expect(normalizeApprovalsRequired('x')).toBe(1);
    expect(normalizeApprovalsRequired(2.9)).toBe(2);
  });
});

