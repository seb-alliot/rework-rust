/**
 * Un élément d'un autre serveur ne se manipule pas depuis le dashboard du sien.
 *
 * Alertes de santé, tâches, notes, clés API et sondages du staff ne se lisent et ne
 * s'écrivent qu'avec le serveur dans le filtre.
 */
import { beforeEach, describe, expect, mock, test } from 'bun:test';
import path from 'node:path';

const HERE = 'guild-here';
const ELSEWHERE = 'guild-elsewhere';

/** Les écritures reçues, par « modèle.méthode ». */
let writes: string[] = [];
/** Le filtre `where` de chaque écriture, pour vérifier qu'il porte le serveur. */
let writeWheres: Array<{ key: string; where: QueryArgs['where'] | undefined }> = [];

type QueryArgs = { where: { guildId?: string; id?: string; code?: string } };

const rows: Record<string, (args: QueryArgs) => unknown> = {
  // Chaque élément appartient à l'autre serveur : un filtre sur `guildId: HERE` ne le trouve pas.
  'staffPoll.findFirst': ({ where }) => (where.guildId === ELSEWHERE
    ? { status: 'OPEN', closesAt: null, options: [{ id: 'opt-1' }] }
    : null),
};

const WRITE_METHODS = new Set(['create', 'update', 'updateMany', 'delete', 'deleteMany', 'upsert']);

const mockDb: object = new Proxy({}, {
  get(_target, model: string) {
    if (model === '$transaction') {
      return async (arg: unknown[] | ((tx: object) => unknown)) => (typeof arg === 'function' ? arg(mockDb) : Promise.all(arg));
    }
    return new Proxy({}, {
      get(_t, method: string) {
        return async (args: QueryArgs) => {
          const key = `${model}.${method}`;
          const row = rows[key];
          if (WRITE_METHODS.has(method)) {
            writes.push(key);
            writeWheres.push({ key, where: args?.where });
            if (row) return row(args);
            return method.endsWith('Many') ? { count: 1 } : {};
          }
          if (row) return row(args);
          if (method === 'findMany') return [];
          if (method === 'count') return 0;
          return null;
        };
      },
    });
  },
});

for (const file of ['../../utils/db.ts', '../../utils/db.js']) {
  mock.module(path.resolve(import.meta.dir, file), () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb, upsertRetryingRace: (upsert: () => Promise<unknown>) => upsert() }));
}

beforeEach(() => { writes = []; writeWheres = []; });

describe('accès entre serveurs', () => {
  test('une alerte de santé d\'un autre serveur ne se résout pas', async () => {
    const { resolveHealthAlert } = await import('../../services/analytics/channelHealthService.js');
    // Le mock ne trouve rien pour ce serveur : l'écriture filtrée ne touche aucune ligne.
    rows['channelHealthAlert.updateMany'] = ({ where }) => ({ count: where.guildId === ELSEWHERE ? 1 : 0 });
    expect(await resolveHealthAlert(HERE, 'alert-1', 'DISMISSED', 'staff-1')).toBe(false);
    expect(await resolveHealthAlert(ELSEWHERE, 'alert-1', 'DISMISSED', 'staff-1')).toBe(true);
  });

  test('tâches, notes manager et clés API ne s\'écrivent que filtrées par serveur', async () => {
    const leadership = await import('../../services/staff/staffLeadershipService.js');
    const management = await import('../../services/staff/staffManagementService.js');

    await leadership.updateTask(HERE, 'task-1', { title: 'x' });
    await leadership.deleteTask(HERE, 'task-1');
    await leadership.deleteManagerNote(HERE, 'note-1');
    await management.deleteAPIKey(HERE, 'key-1');

    expect(writeWheres).toEqual([
      { key: 'staffTask.update', where: { id: 'task-1', guildId: HERE } },
      { key: 'staffTask.delete', where: { id: 'task-1', guildId: HERE } },
      { key: 'staffManagerNote.delete', where: { id: 'note-1', guildId: HERE } },
      { key: 'aPIKey.update', where: { id: 'key-1', guildId: HERE } },
    ]);
  });

  test('on ne vote pas au sondage d\'un autre serveur, ni pour une option hors sondage', async () => {
    const { castPollVote } = await import('../../services/staff/staffLeadershipService.js');

    await expect(castPollVote(HERE, 'poll-1', 'staff-1', 'opt-1')).rejects.toThrow('Sondage introuvable.');
    await expect(castPollVote(ELSEWHERE, 'poll-1', 'staff-1', 'opt-autre')).rejects.toThrow('Option introuvable.');
    expect(writes).toEqual([]);

    await castPollVote(ELSEWHERE, 'poll-1', 'staff-1', 'opt-1');
    expect(writes).toEqual(['staffPollVote.upsert']);
  });
});
