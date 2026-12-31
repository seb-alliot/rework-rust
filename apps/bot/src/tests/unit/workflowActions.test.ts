import { describe, expect, test } from 'bun:test';
import {
  ACTION_LIBRARY,
  availableActions,
  compileRecipe,
  decompileGraph,
  getNodeDef,
  hasBlockingIssue,
  validateGraph,
  type Recipe,
} from '@kotbo/shared';

describe('actions de la bibliothèque', () => {
  /**
   * L'éditeur simple compile chaque champ vers le port du même nom : un champ
   * sans port correspondant serait perdu en silence à l'enregistrement.
   */
  test('chaque champ correspond à un port du nœud moteur', () => {
    for (const action of ACTION_LIBRARY) {
      const def = getNodeDef(action.type);
      expect(def?.category).toBe('action');

      const ports = new Set(def!.inputs.map((port) => port.id));
      const config = new Set((def!.config ?? []).map((field) => field.key));
      for (const field of action.fields) {
        expect(field.option ? config.has(field.key) : ports.has(field.key)).toBe(true);
      }
    }
  });

  test('les actions sur un membre ne sont proposées qu\'avec un membre', () => {
    const onSchedule = availableActions('OnSchedule').map((action) => action.type);
    expect(onSchedule).toContain('SendLogMessage');
    expect(onSchedule).not.toContain('GiveCoins');
    expect(onSchedule).not.toContain('AddTemporaryRole');
    expect(onSchedule).not.toContain('AddMemberNote');

    const onJoin = availableActions('OnMemberJoin').map((action) => action.type);
    expect(onJoin).toEqual(expect.arrayContaining(['GiveCoins', 'RemoveCoins', 'GiveXp', 'AddTemporaryRole', 'AddMemberNote']));
  });

  test('répondre à un message n\'est proposé qu\'avec un message', () => {
    expect(availableActions('OnMemberJoin').map((action) => action.type)).not.toContain('ReplyToMessage');
    expect(availableActions('OnMessageSend').map((action) => action.type)).toContain('ReplyToMessage');
  });

  test('une recette utilisant toutes les nouvelles actions se compile et se relit', () => {
    const recipe: Recipe = {
      trigger: { type: 'OnMessageSend' },
      steps: [
        {
          id: 'reply', kind: 'action', action: 'ReplyToMessage',
          values: {
            text: { from: 'text', template: 'Merci {member.displayName} !' },
            message: { from: 'context', path: 'message' },
          },
        },
        {
          id: 'temp', kind: 'action', action: 'AddTemporaryRole',
          values: {
            role: { from: 'role', roleId: '42' },
            member: { from: 'context', path: 'member' },
            minutes: { from: 'number', value: 90 },
          },
        },
        {
          id: 'coins', kind: 'action', action: 'GiveCoins',
          values: { amount: { from: 'number', value: 25 }, member: { from: 'context', path: 'member' } },
        },
        {
          id: 'debit', kind: 'action', action: 'RemoveCoins',
          values: { amount: { from: 'number', value: 5 }, member: { from: 'context', path: 'member' } },
        },
        {
          id: 'xp', kind: 'action', action: 'GiveXp',
          values: { amount: { from: 'number', value: 100 }, member: { from: 'context', path: 'member' } },
        },
        {
          id: 'note', kind: 'action', action: 'AddMemberNote',
          values: { text: { from: 'text', template: 'A écrit dans {channel.name}' }, member: { from: 'context', path: 'member' } },
        },
        {
          id: 'log', kind: 'action', action: 'SendLogMessage',
          values: { text: { from: 'text', template: '{member.tag} a été récompensé' } },
        },
      ],
    };

    const graph = compileRecipe(recipe);
    expect(hasBlockingIssue(validateGraph(graph))).toBe(false);
    expect(decompileGraph(graph)).toEqual(recipe);
  });
});
