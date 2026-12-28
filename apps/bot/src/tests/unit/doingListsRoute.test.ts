/**
 * Listes de suivi : un élément ne s'épingle que depuis un module relié à la
 * liste et seulement s'il appartient au serveur, une étape pleine refuse une
 * carte de plus, attribuer une carte la pose dans le planning, et l'écriture
 * suit le droit de la section, pas le seul droit de configuration.
 */
import { describe, expect, test, mock, beforeEach } from 'bun:test';
import path from 'node:path';
import { DASHBOARD_ACCESS_ADMIN } from '../../api/shared.js';
import { completeModuleMock } from '../helpers/moduleMock.js';
import { mockDashboardGate } from '../helpers/honoDashboard.js';

type Column = { id: string; name: string; position: number; wipLimit: number | null; isDone: boolean };

let listRow: { id: string; guildId: string; name: string; modules: string[] } | null = null;
let ticketRow: { reason: string; username: string } | null = null;
let columnRows: Column[] = [];
let itemCount = 0;
let itemRow: Record<string, unknown> | null = null;
// Autres cartes du serveur, par identifiant (cible d'un lien, parente).
let otherRows: Record<string, Record<string, unknown>> = {};
let existingLink: { id: string } | null = null;
let featureRights: Record<string, { canView: boolean; canModerate: boolean; canConfigure: boolean; canDelete: boolean }> = {};

const createItem = mock(async ({ data }: { data: Record<string, unknown> }) => ({ id: 'item-1', ...data }));
const updateItem = mock(async ({ data }: { data: Record<string, unknown> }) => ({ id: 'item-1', ...data }));
const updateTask = mock(async ({ data }: { data: Record<string, unknown> }) => ({ id: 'task-1', ...data }));
const createTask = mock(async () => ({ id: 'task-1' }));
const createLink = mock(async ({ data }: { data: Record<string, unknown> }) => ({
  id: 'link-1',
  type: data.type,
  from: refRow(data.fromId as string),
  to: refRow(data.toId as string),
}));
const findRow = (id?: string) => (id === 'item-1' ? itemRow : id ? otherRows[id] ?? null : null);
function refRow(id: string) {
  return { id, listId: 'list-1', number: 1, title: id, type: 'TASK', list: { key: 'BOUT' }, column: { isDone: false } };
}
const mockDb: Record<string, unknown> = {
  doingList: { findFirst: mock(async () => listRow), update: mock(async () => ({ nextNumber: 8 })) },
  doingListColumn: { findMany: mock(async () => columnRows) },
  doingListItem: {
    count: mock(async () => itemCount),
    findFirst: mock(async ({ where }: { where: { id?: string } }) => findRow(where.id)),
    findUnique: mock(async ({ where }: { where: { id?: string } }) => findRow(where.id)),
    findMany: mock(async () => []),
    findUniqueOrThrow: mock(async () => itemRow),
    create: createItem,
    update: updateItem,
  },
  doingListEvent: { create: mock(async () => ({})) },
  doingListItemLink: { findFirst: mock(async () => existingLink), count: mock(async () => 0), create: createLink },
  staffMember: { findFirst: mock(async ({ where }: { where: { id: string } }) => (where.id === 'staff-2' ? { id: 'staff-2' } : null)) },
  staffTask: { findUnique: mock(async () => null), update: updateTask, delete: mock(async () => ({})) },
  ticket: { findFirst: mock(async () => ticketRow) },
  suggestion: { findFirst: mock(async () => null) },
  dashboardAuditLog: { create: mock(async () => ({})) },
};
mockDb.$transaction = mock(async (run: (tx: unknown) => unknown) => run(mockDb));

for (const dbPath of ['../../utils/db.ts', '../../utils/db.js']) {
  mock.module(path.resolve(__dirname, dbPath), () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));
}

const featureGatePath = path.resolve(__dirname, '../../api/routes/dashboard/featureGate.ts');
for (const suffix of ['../../api/routes/dashboard/featureGate.ts', '../../api/routes/dashboard/featureGate.js']) {
  mock.module(path.resolve(__dirname, suffix), () => completeModuleMock(featureGatePath, {
    getCachedFeatureAccess: mock(async () => featureRights),
  }));
}

const leadershipPath = path.resolve(__dirname, '../../services/staff/staffLeadershipService.ts');
for (const suffix of ['../../services/staff/staffLeadershipService.ts', '../../services/staff/staffLeadershipService.js']) {
  mock.module(path.resolve(__dirname, suffix), () => completeModuleMock(leadershipPath, { createTask }));
}

mockDashboardGate(DASHBOARD_ACCESS_ADMIN, { userId: 'user-1', username: 'Staff' });
const { columnForTaskStatus, taskStatusForColumn } = await import('../../services/staff/doingListTaskSync.js');
const BOARD: Column[] = [
  { id: 'col-todo', name: 'À faire', position: 0, wipLimit: null, isDone: false },
  { id: 'col-doing', name: 'En cours', position: 1, wipLimit: null, isDone: false },
  { id: 'col-done', name: 'Terminé', position: 2, wipLimit: null, isDone: true },
];

beforeEach(() => {
  listRow = { id: 'list-1', guildId: 'guild-1', name: 'Projet', modules: ['tickets'] };
  ticketRow = { reason: 'Bug boutique', username: 'alice' };
  columnRows = BOARD.map((column) => ({ ...column }));
  itemCount = 0;
  itemRow = null;
  otherRows = {};
  existingLink = null;
  featureRights = {};
  for (const fn of [createItem, updateItem, updateTask, createTask, createLink]) fn.mockClear();
});

describe('étapes et avancement des tâches', () => {
  test("l'étape donne le statut de la tâche", () => {
    expect(taskStatusForColumn(BOARD, 'col-todo')).toBe('PENDING');
    expect(taskStatusForColumn(BOARD, 'col-doing')).toBe('IN_PROGRESS');
    expect(taskStatusForColumn(BOARD, 'col-done')).toBe('COMPLETED');
  });

  test('le statut de la tâche ramène la carte dans la bonne étape', () => {
    expect(columnForTaskStatus(BOARD, 'PENDING')).toBe('col-todo');
    expect(columnForTaskStatus(BOARD, 'IN_PROGRESS')).toBe('col-doing');
    expect(columnForTaskStatus(BOARD, 'COMPLETED')).toBe('col-done');
    expect(columnForTaskStatus(BOARD.filter((column) => !column.isDone), 'COMPLETED')).toBeNull();
  });
});
