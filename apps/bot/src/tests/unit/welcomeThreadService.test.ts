import { describe, expect, mock, test } from 'bun:test';
import path from 'node:path';

const db = {
  reactionRoleMenu: { findFirst: mock(async (): Promise<unknown> => null) },
  welcomeThreadConfig: { findMany: mock(async (): Promise<unknown[]> => []) },
  welcomeThreadCreated: { findMany: mock(async (): Promise<unknown[]> => []), deleteMany: mock(async () => ({ count: 1 })) },
};

const moduleMocks: Array<[string, () => Record<string, unknown>]> = [
  ['../../utils/db', () => ({ default: db, prisma: db, prismaRead: db })],
  ['../../utils/logger', () => ({
    logger: {
      info: mock(() => undefined),
      warn: mock(() => undefined),
      error: mock(() => undefined),
      debug: mock(() => undefined),
    },
  })],
];

for (const [relativePath, factory] of moduleMocks) {
  const tsPath = path.resolve(import.meta.dir, `${relativePath}.ts`);
  const jsPath = path.resolve(import.meta.dir, `${relativePath}.js`);
  mock.module(tsPath, factory);
  mock.module(jsPath, factory);
}

const {
  clampStepDelay,
  MAX_THREAD_STEPS,
} = await import('../../services/features/welcomeThreadService.js');

describe('clampStepDelay', () => {
  test('borne les valeurs trop petites et trop grandes', () => {
    expect(clampStepDelay(0)).toBe(250);
    expect(clampStepDelay(-500)).toBe(250);
    expect(clampStepDelay(999_999)).toBe(120_000);
  });

  test('conserve les valeurs valides', () => {
    expect(clampStepDelay(3000)).toBe(3000);
  });

  test('gère les valeurs non finies', () => {
    expect(clampStepDelay(Number.NaN)).toBe(250);
    expect(clampStepDelay(Number.POSITIVE_INFINITY)).toBe(250);
  });
});

describe('MAX_THREAD_STEPS', () => {
  test('la limite de séquence est raisonnable', () => {
    expect(MAX_THREAD_STEPS).toBe(20);
  });
});
