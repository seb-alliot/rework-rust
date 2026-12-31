/**
 * Délai de récupération et variables persistantes.
 *
 * Le délai ne laisse passer qu'une fois par période (pour le membre, le salon
 * ou le serveur). Les variables sont des compteurs du serveur, partagés entre
 * ses automatisations, tenus pour un membre ou pour tout le serveur. Les deux
 * vivent hors du graphe : le moteur ne les touche qu'au travers des effets,
 * ce qui permet à l'essai à blanc de ne rien écrire.
 */
import { describe, expect, test } from 'bun:test';
import {
  compileRecipe,
  decompileGraph,
  hasBlockingIssue,
  validateGraph,
  type Recipe,
  type RecipeStep,
  type WorkflowGraph,
} from '@kotbo/shared';

function node(id: string, type: string, config?: Record<string, unknown>) {
  return { id, type, position: { x: 0, y: 0 }, config };
}
function edge(source: string, sourceHandle: string, target: string, targetHandle: string) {
  return { id: `${source}.${sourceHandle}->${target}.${targetHandle}`, source, sourceHandle, target, targetHandle };
}

// ── Recettes ─────────────────────────────────────────────────────────────────

const limitedReward: Recipe = {
  trigger: { type: 'OnMessageSend' },
  steps: [
    { id: 'cd', kind: 'cooldown', seconds: 3600, scope: 'member' },
    {
      id: 'give',
      kind: 'action',
      action: 'GiveXp',
      values: { amount: { from: 'number', value: 10 }, member: { from: 'context', path: 'member' } },
    },
  ],
};

describe('délai de récupération dans les recettes', () => {
  test('se compile en un nœud de délai valide', () => {
    const graph = compileRecipe(limitedReward);
    const cooldown = graph.nodes.find((entry) => entry.type === 'Cooldown');

    expect(cooldown?.config).toEqual({ seconds: 3600, scope: 'member' });
    expect(hasBlockingIssue(validateGraph(graph))).toBeFalse();
  });

  test('se relit tel qu il a été écrit', () => {
    expect(decompileGraph(compileRecipe(limitedReward))).toEqual(limitedReward);
  });

  test('un délai dont la sortie « En attente » mène quelque part reste au graphe', () => {
    const graph = compileRecipe(limitedReward);
    graph.nodes.push(node('late', 'SendMessage'));
    graph.edges.push(edge('cd', 'blocked', 'late', 'exec'));

    expect(decompileGraph(graph)).toBeNull();
  });

  test('prévient quand le déclencheur ne fournit pas le membre visé', () => {
    const graph: WorkflowGraph = {
      nodes: [node('t', 'OnSchedule', { cron: '0 9 * * *' }), node('cd', 'Cooldown', { seconds: 60, scope: 'member' })],
      edges: [edge('t', 'next', 'cd', 'exec')],
    };

    const issue = validateGraph(graph).find((entry) => entry.code === 'COOLDOWN_SCOPE');
    expect(issue?.severity).toBe('warning');
    expect(issue?.nodeId).toBe('cd');
  });
});

describe('variables dans les recettes', () => {
  const counting: Recipe = {
    trigger: { type: 'OnMessageSend' },
    steps: [
      {
        id: 'add',
        kind: 'action',
        action: 'AddToVariable',
        values: { amount: { from: 'number', value: 1 }, member: { from: 'context', path: 'member' }, name: { from: 'text', template: 'messages' } },
      },
      {
        id: 'check',
        kind: 'condition',
        match: 'all',
        tests: [{ id: 't1', condition: 'variable.member', name: 'messages', operator: 'gte', value: { from: 'number', value: 10 } }],
        then: [{
          id: 'reset',
          kind: 'action',
          action: 'SetVariable',
          values: { amount: { from: 'number', value: 0 }, name: { from: 'text', template: 'messages' } },
        }],
        otherwise: [],
      },
    ],
  };

  test('se compile en nœuds de variable valides', () => {
    const graph = compileRecipe(counting);

    expect(graph.nodes.find((entry) => entry.id === 'add')?.config).toEqual({ name: 'messages' });
    expect(graph.nodes.some((entry) => entry.type === 'GetVariable' && entry.config?.name === 'messages')).toBeTrue();
    expect(hasBlockingIssue(validateGraph(graph))).toBeFalse();
  });

  test('se relit avec le nom de la variable et sa portée', () => {
    const read = decompileGraph(compileRecipe(counting));
    const condition = read?.steps[1];

    expect(read?.steps[0]).toEqual(counting.steps[0]);
    expect(condition?.kind).toBe('condition');
    if (condition?.kind === 'condition') {
      expect(condition.tests[0]).toMatchObject({ condition: 'variable.member', name: 'messages', operator: 'gte', value: { from: 'number', value: 10 } });
      expect(condition.then).toEqual((counting.steps[1] as { then: RecipeStep[] }).then);
    }
  });

  test('distingue la variable du serveur de celle du membre', () => {
    const server: Recipe = {
      trigger: { type: 'OnMessageSend' },
      steps: [{
        id: 'check',
        kind: 'condition',
        match: 'all',
        tests: [{ id: 't1', condition: 'variable.server', name: 'total', operator: 'gt', value: { from: 'number', value: 100 } }],
        then: [],
        otherwise: [],
      }],
    };

    const read = decompileGraph(compileRecipe(server));
    const condition = read?.steps[0];
    expect(condition?.kind === 'condition' && condition.tests[0]).toMatchObject({ condition: 'variable.server', name: 'total' });
  });

  test('refuse une variable sans nom', () => {
    const graph = compileRecipe({
      trigger: { type: 'OnMessageSend' },
      steps: [{ id: 'add', kind: 'action', action: 'AddToVariable', values: { amount: { from: 'number', value: 1 } } }],
    });

    expect(validateGraph(graph).some((entry) => entry.code === 'VARIABLE_NAME' && entry.severity === 'error')).toBeTrue();
  });
});
