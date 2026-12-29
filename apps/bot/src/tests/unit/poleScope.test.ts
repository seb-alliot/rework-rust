import { describe, expect, mock, test } from 'bun:test';
import { managedPoleIds } from '@kotbo/shared';

const poles = [
  { id: 'mod', parentHierarchyId: null, responsableUserId: 'chef' },
  { id: 'mod-nuit', parentHierarchyId: 'mod', responsableUserId: null },
  { id: 'anim', parentHierarchyId: null, responsableUserId: null },
];
const members: Record<string, string> = { nuit: 'mod-nuit', animateur: 'anim' };

const db = {
  staffHierarchy: { findMany: async () => poles },
  staffMember: {
    findFirst: async ({ where }: { where: { OR: [{ userId: string }] } }) => {
      const pole = members[where.OR[0].userId];
      return pole ? { grade: `grade-${pole}`, hierarchyGrades: [{ hierarchyId: pole }] } : null;
    },
  },
  staffRole: {
    findFirst: async ({ where }: { where: { name: string } }) => ({ hierarchyId: where.name.replace('grade-', '') }),
  },
};
mock.module('../../utils/db.js', () => ({ default: db, prisma: db, prismaRead: db }));

describe('cloisonnement par pôle', () => {
  test('le périmètre descend dans les sous-pôles, et personne d’autre n’est cloisonné', () => {
    expect([...managedPoleIds(poles, 'chef')!]).toEqual(['mod', 'mod-nuit']);
    expect(managedPoleIds(poles, 'autre')).toBeNull();
  });

});
