import { describe, expect, test } from 'bun:test';
import {
  defaultTempVoicePolicy,
  LEGACY_OWNER_POWERS,
  MAX_ADDITIONAL_GENERATORS,
  MAX_AUTO_ALLOW_ROLES,
  normalizeTempVoiceGeneratorsInput,
  normalizeTempVoicePolicy,
} from '../../services/features/tempVoiceService.js';
const OWNER = '200000000000000000';
const VIP_ROLE = '300000000000000000';
const OTHER_ROLE = '400000000000000000';

describe('normalizeTempVoicePolicy', () => {
  test('une configuration absente rend le comportement historique', () => {
    // Les serveurs configures avant ce réglage n'ont rien en base. Leur rendre
    // autre chose que l'ancien comportement changerait leurs salons sans que
    // personne n'ait rien demande.
    const policy = normalizeTempVoicePolicy(undefined);

    expect(policy).toEqual(defaultTempVoicePolicy());
    expect(policy.ownerPowers).toEqual([...LEGACY_OWNER_POWERS]);
    expect(policy.textChat).toBe('inherit');
  });

  test('une liste de pouvoirs vide est respectée, contrairement à une absence', () => {
    // La nuance porte tout le réglage : « je ne veux aucun pouvoir » et « je
    // n'ai jamais touché à ce champ » arrivent tous deux sous forme falsy.
    expect(normalizeTempVoicePolicy({ ownerPowers: [] }).ownerPowers).toEqual([]);
    expect(normalizeTempVoicePolicy({}).ownerPowers).toEqual([...LEGACY_OWNER_POWERS]);
  });

  test('borne la limite de places à ce que Discord accepte', () => {
    expect(normalizeTempVoicePolicy({ userLimit: 5000 }).userLimit).toBe(99);
    expect(normalizeTempVoicePolicy({ userLimit: -3 }).userLimit).toBe(0);
    expect(normalizeTempVoicePolicy({ userLimit: 7.9 }).userLimit).toBe(7);
    expect(normalizeTempVoicePolicy({ userLimit: 'douze' }).userLimit).toBe(0);
  });

  test('écarte les identifiants de rôle qui n\'en sont pas', () => {
    const policy = normalizeTempVoicePolicy({
      autoAllowRoleIds: [VIP_ROLE, 'everyone', '42', null, VIP_ROLE],
    });

    expect(policy.autoAllowRoleIds).toEqual([VIP_ROLE]);
  });

  test('plafonne le nombre de rôles autorisés d\'office', () => {
    const tooMany = Array.from({ length: MAX_AUTO_ALLOW_ROLES + 5 }, (_, i) => String(100000000000000000n + BigInt(i)));

    expect(normalizeTempVoicePolicy({ autoAllowRoleIds: tooMany }).autoAllowRoleIds).toHaveLength(MAX_AUTO_ALLOW_ROLES);
  });

  test('un mode de chat inconnu retombe sur l\'héritage', () => {
    expect(normalizeTempVoicePolicy({ textChat: 'members' }).textChat).toBe('inherit');
    expect(normalizeTempVoicePolicy({ textChat: 'locked' }).textChat).toBe('locked');
    expect(normalizeTempVoicePolicy({ textChat: 'nobody' }).textChat).toBe('nobody');
    expect(normalizeTempVoicePolicy({ textChat: 'inVoice' }).textChat).toBe('inVoice');
    expect(normalizeTempVoicePolicy({ textChat: 'personne' }).textChat).toBe('inherit');
  });

  test('écarte un pouvoir inventé', () => {
    expect(normalizeTempVoicePolicy({ ownerPowers: ['mute', 'administrator'] }).ownerPowers).toEqual(['mute']);
  });
});

describe('normalizeTempVoiceGeneratorsInput', () => {
  test('écarte une entrée sans salon plutôt que de la corriger', () => {
    // La route ecrivait le corps de la requête tel quel : un générateur sans
    // salon s'affichait dans la page comme une ligne active qui ne déclenchait
    // jamais rien.
    const generators = normalizeTempVoiceGeneratorsInput([
      { nameTemplate: 'Salon' },
      { channelId: 'pas-un-id' },
      { channelId: VIP_ROLE },
    ]);

    expect(generators).toHaveLength(1);
    expect(generators[0]?.channelId).toBe(VIP_ROLE);
  });

  test('un même salon générateur n\'apparaît qu\'une fois', () => {
    const generators = normalizeTempVoiceGeneratorsInput([
      { channelId: VIP_ROLE, nameTemplate: 'Premier' },
      { channelId: VIP_ROLE, nameTemplate: 'Jamais atteint' },
    ]);

    expect(generators).toHaveLength(1);
    expect(generators[0]?.nameTemplate).toBe('Premier');
  });

  test('n\'accepte que des tableaux', () => {
    // Le JSON vient de la base : un objet, une chaîne ou `null` y traînent dès
    // qu'une version antérieure - ou une écriture à la main - l'a déposé.
    expect(normalizeTempVoiceGeneratorsInput({ channelId: VIP_ROLE })).toEqual([]);
    expect(normalizeTempVoiceGeneratorsInput('texte')).toEqual([]);
    expect(normalizeTempVoiceGeneratorsInput(null)).toEqual([]);
  });

  test('conserve les champs d\'une entrée valide', () => {
    // Même exigence qu'à la résolution, mais à l'écriture : la page envoie ces
    // quatre champs, la base doit les garder.
    expect(normalizeTempVoiceGeneratorsInput([{
      channelId: VIP_ROLE,
      categoryId: OWNER,
      nameTemplate: '🎮 {user}',
      requiredRoleId: OTHER_ROLE,
    }])).toEqual([expect.objectContaining({
      channelId: VIP_ROLE,
      categoryId: OWNER,
      nameTemplate: '🎮 {user}',
      requiredRoleId: OTHER_ROLE,
    })]);
  });

  test('plafonne la liste', () => {
    const tooMany = Array.from({ length: MAX_ADDITIONAL_GENERATORS + 10 }, (_, i) => ({
      channelId: String(100000000000000000n + BigInt(i)),
    }));

    expect(normalizeTempVoiceGeneratorsInput(tooMany)).toHaveLength(MAX_ADDITIONAL_GENERATORS);
  });

  test('écarte un générateur posé sur le salon du principal', () => {
    // La resolution place le principal en tête et s'arrête au premier salon qui
    // correspond : un additionnel sur le même salon ne serait jamais atteint,
    // et la page afficherait pourtant deux générateurs distincts.
    const entries = [{ channelId: VIP_ROLE }, { channelId: OTHER_ROLE }];

    expect(normalizeTempVoiceGeneratorsInput(entries, undefined, VIP_ROLE))
      .toEqual([expect.objectContaining({ channelId: OTHER_ROLE })]);
  });

  test('normalise la politique de chaque entrée', () => {
    const [generator] = normalizeTempVoiceGeneratorsInput([
      { channelId: VIP_ROLE, userLimit: 400, textChat: 'nawak', autoAllowRoleIds: ['x'] },
    ]);

    expect(generator?.userLimit).toBe(99);
    expect(generator?.textChat).toBe('inherit');
    expect(generator?.autoAllowRoleIds).toEqual([]);
  });

  test('un gabarit vide retombe sur le gabarit par défaut', () => {
    const [generator] = normalizeTempVoiceGeneratorsInput([{ channelId: VIP_ROLE, nameTemplate: '   ' }]);

    expect(generator?.nameTemplate).toContain('{user}');
  });
});
