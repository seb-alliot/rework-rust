import { beforeEach, describe, expect, mock, test } from 'bun:test';
import path from 'node:path';
import type { RustAnswer } from '../../services/core/askRustBot.js';
import { completeModuleMock } from '../helpers/moduleMock.js';

const ADMITTED: RustAnswer = { state: 'answered', answer: { admitted: true } };
const REFUSED: RustAnswer = { state: 'answered', answer: { admitted: false } };

let answer: RustAnswer;
const asked: string[] = [];

const rust = {
  askRustBot: mock(async (_module: string, _name: string, _guildId: string, body: { userId: string }) => {
    asked.push(body.userId);
    return answer;
  }),
};
for (const ext of ['ts', 'js']) {
  const file = path.resolve(import.meta.dir, '../../services/core/askRustBot');
  mock.module(`${file}.${ext}`, () => completeModuleMock(`${file}.ts`, rust));
}

const { admitJoiningMember, wasRefusedOnArrival } = await import('../../services/moderation/joinAdmissionService.js');

let counter = 0;
function member(id?: string, joinedTimestamp = Date.now()) {
  counter += 1;
  return { id: id ?? `user-${counter}`, joinedTimestamp, guild: { id: 'guild-1' } } as never;
}

beforeEach(() => {
  answer = ADMITTED;
  asked.length = 0;
});

describe('admission des arrivées', () => {
  test('un membre refusé l\'est pour tous les écouteurs', async () => {
    answer = REFUSED;
    const newcomer = member();
    const verdicts = await Promise.all([admitJoiningMember(newcomer), admitJoiningMember(newcomer), admitJoiningMember(newcomer)]);
    expect(verdicts).toEqual([false, false, false]);
    expect(asked).toHaveLength(1);
  });

  test('les contrôles ne tournent qu\'une fois par arrivée', async () => {
    const newcomer = member();
    await Promise.all([admitJoiningMember(newcomer), admitJoiningMember(newcomer)]);
    expect(asked).toEqual([(newcomer as { id: string }).id]);
  });

  test('un membre accepté est admis', async () => {
    expect(await admitJoiningMember(member())).toBe(true);
  });

  test('sans réponse du bot Rust, le membre entre', async () => {
    answer = { state: 'unanswered', status: 503, reason: 'bot arrêté' };
    expect(await admitJoiningMember(member())).toBe(true);
  });

  test('un membre refoulé qui revient aussitôt repasse les contrôles', async () => {
    answer = REFUSED;
    expect(await admitJoiningMember(member('revenant', 1_000))).toBe(false);

    // Il revient : cette fois il est refoulé à nouveau, et non laissé sans contrôle.
    expect(await admitJoiningMember(member('revenant', 2_000))).toBe(false);
    expect(asked.filter((id) => id === 'revenant')).toHaveLength(2);
  });

  test('le départ d\'un compte refoulé est reconnu, même pendant les contrôles', async () => {
    answer = REFUSED;
    const newcomer = member('refoule');
    const verdict = admitJoiningMember(newcomer);
    // L'expulsion provoque le départ avant que le verdict ne soit rendu.
    expect(await wasRefusedOnArrival('guild-1', 'refoule')).toBe(true);
    await verdict;
  });

  test('le départ d\'un membre admis, ou inconnu, reste un départ ordinaire', async () => {
    await admitJoiningMember(member('admis'));
    expect(await wasRefusedOnArrival('guild-1', 'admis')).toBe(false);
    expect(await wasRefusedOnArrival('guild-1', 'jamais-vu')).toBe(false);
  });
});
