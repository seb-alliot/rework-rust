/**
 * Déclencheurs d'ancienneté et d'inactivité, et message tenu à jour.
 *
 * Les deux déclencheurs ne viennent pas d'un événement Discord : un balayage
 * périodique cherche les membres dont le seuil est tombé depuis le passage
 * précédent. Le message tenu à jour est publié une fois, puis modifié.
 */
import { describe, expect, test } from 'bun:test';
import { MAX_MEMBER_DAYS, readMemberDays, validateGraph, type WorkflowGraph } from '@kotbo/shared';

function node(id: string, type: string, config?: Record<string, unknown>) {
  return { id, type, position: { x: 0, y: 0 }, config };
}
function edge(source: string, sourceHandle: string, target: string, targetHandle: string) {
  return { id: `${source}.${sourceHandle}->${target}.${targetHandle}`, source, sourceHandle, target, targetHandle };
}

function tenure(days: unknown): WorkflowGraph {
  return {
    nodes: [node('t', 'OnMemberTenure', { days }), node('a', 'SendDM', { text: 'Merci !' })],
    edges: [edge('t', 'next', 'a', 'exec'), edge('t', 'member', 'a', 'member')],
  };
}

describe('nombre de jours des déclencheurs de membre', () => {
  test('lit le nombre de jours réglé', () => {
    expect(readMemberDays(tenure(30))).toBe(30);
    expect(readMemberDays(tenure('365'))).toBe(365);
  });

  test('refuse un nombre absent, nul ou au-delà du plafond', () => {
    for (const days of [undefined, 0, -3, 1.5, MAX_MEMBER_DAYS + 1, 'abc']) {
      expect(readMemberDays(tenure(days))).toBeNull();
      expect(validateGraph(tenure(days)).some((issue) => issue.code === 'INVALID_MEMBER_DAYS')).toBe(true);
    }
  });

  test('un nombre valide ne lève aucune erreur', () => {
    expect(validateGraph(tenure(30)).filter((issue) => issue.severity === 'error')).toEqual([]);
  });
});
