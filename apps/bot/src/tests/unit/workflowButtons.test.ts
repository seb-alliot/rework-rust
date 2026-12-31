import { describe, expect, test } from 'bun:test';
import {
  availableConditions,
  compileRecipe,
  contextTokens,
  decompileGraph,
  getNodeDef,
  normalizeButtonKey,
  parseButtonKeyFilter,
  type Recipe,
} from '@kotbo/shared';

describe('normalizeButtonKey', () => {
  test('minuscules, sans accents, mots reliés par des tirets', () => {
    expect(normalizeButtonKey("  S'inscrire au Tournoi ")).toBe('s-inscrire-au-tournoi');
    expect(normalizeButtonKey('Équipe Rouge')).toBe('equipe-rouge');
  });

  test('un libellé sans lettre ni chiffre ne donne aucune clé', () => {
    expect(normalizeButtonKey('🎉')).toBe('');
  });

  test('plafonne la longueur sans finir par un tiret', () => {
    const key = normalizeButtonKey(`${'a'.repeat(31)} b`);
    expect(key.length).toBeLessThanOrEqual(32);
    expect(key.endsWith('-')).toBe(false);
  });
});

describe('filtre du déclencheur « Clic sur un bouton »', () => {

  test('les clés saisies sont normalisées comme à l’envoi', () => {
    expect(parseButtonKeyFilter("S'inscrire, Annulation;\nautre")).toEqual(['s-inscrire', 'annulation', 'autre']);
  });
});

describe('catalogue', () => {
  test('le déclencheur expose le membre, la clé, le libellé, le salon et le message', () => {
    const def = getNodeDef('OnButtonClick');
    expect(def?.category).toBe('trigger');
    expect(def?.event).toBe('button:click');
    expect(contextTokens('OnButtonClick').map((token) => token.path)).toEqual(
      expect.arrayContaining(['member', 'button', 'label', 'channel', 'message']),
    );
  });

  test('les envois de message et d’embed proposent des boutons', () => {
    for (const type of ['SendMessage', 'SendEmbed']) {
      expect(getNodeDef(type)?.config?.some((field) => field.key === 'buttons' && field.type === 'textarea')).toBe(true);
    }
  });

  test('les boutons saisis dans l’éditeur simple sont rangés dans la configuration du nœud', () => {
    const recipe: Recipe = {
      trigger: { type: 'OnMemberJoin' },
      steps: [{
        id: 's1',
        kind: 'action',
        action: 'SendMessage',
        values: {
          text: { from: 'text', template: 'Bienvenue' },
          channel: { from: 'channel', channelId: 'c1' },
          buttons: { from: 'text', template: 'Règlement | regles' },
        },
      }],
    };
    const node = compileRecipe(recipe).nodes.find((candidate) => candidate.type === 'SendMessage');
    expect(node?.config?.buttons).toBe('Règlement | regles');
  });
});

describe('condition « la clé du bouton est »', () => {
  test('proposée seulement au clic sur un bouton', () => {
    expect(availableConditions('OnButtonClick').map((condition) => condition.key)).toContain('button.is');
    expect(availableConditions('OnMemberJoin').map((condition) => condition.key)).not.toContain('button.is');
  });
  test('la valeur saisie est comparée comme une clé : le libellé retrouve sa clé', () => {
    const recipe: Recipe = {
      trigger: { type: 'OnButtonClick' },
      steps: [{
        id: 'c',
        kind: 'condition',
        match: 'all',
        tests: [{ id: 't', condition: 'button.is', value: { from: 'text', template: "S'inscrire" } }],
        then: [],
        otherwise: [],
      }],
    };
    const [step] = decompileGraph(compileRecipe(recipe))?.steps ?? [];
    expect(step?.kind === 'condition' && step.tests[0]?.value).toEqual({ from: 'text', template: 's-inscrire' });
  });

  test('un texte composé de jetons est laissé tel quel', () => {
    const recipe: Recipe = {
      trigger: { type: 'OnButtonClick' },
      steps: [{
        id: 'c',
        kind: 'condition',
        match: 'all',
        tests: [{ id: 't', condition: 'button.is', value: { from: 'text', template: '{label}' } }],
        then: [],
        otherwise: [],
      }],
    };
    const [step] = decompileGraph(compileRecipe(recipe))?.steps ?? [];
    expect(step?.kind === 'condition' && step.tests[0]?.value).toEqual({ from: 'text', template: '{label}' });
  });
});
