/**
 * Annuaire des guildes et édition de sa propre guilde.
 *
 * Les guildes n'étaient visibles que de l'intérieur : sans connaître le nom exact d'une
 * guilde, il était impossible d'en trouver une à rejoindre, et impossible de savoir ce
 * qu'on rejoignait. L'annuaire rend la fiche de n'importe quelle guilde consultable, qu'on
 * en soit membre ou non.
 */

import prisma from '../../../utils/db.js';
import { RPG_GUILD_NAME_MIN, RPG_GUILD_NAME_MAX } from '../economyService.js';
import { LocalizedError } from '../../../utils/userFacingError.js';
import * as m from '../../../lib/paraglide/messages.js';

/** Description : assez pour se présenter, pas assez pour faire déborder un embed. */
export const RPG_GUILD_DESCRIPTION_MAX = 300;

/**
 * Places d'une guilde : dix, plus deux par niveau.
 * Dupliqué de `joinRpgGuild`, qui l'applique à l'inscription ; l'annuaire doit afficher
 * exactement la limite qui sera opposée au joueur au moment de rejoindre.
 */
export function guildMemberCapacity(level: number): number {
  return 10 + level * 2;
}

export type GuildEdit = {
  name?: string;
  description?: string;
  emoji?: string;
};

/**
 * Un emoji d'étendard tient en un seul glyphe.
 *
 * Discord refuse l'embed entier si l'emoji d'un champ est invalide : on préfère refuser
 * la saisie ici, avec un message clair, plutôt que de casser l'écran de guilde ensuite.
 * Le test compte les points de code visibles, séquences ZWJ et modificateurs compris.
 */
export function isSingleEmoji(value: string): boolean {
  const trimmed = value.trim();
  if (trimmed.length === 0 || trimmed.length > 16) return false;

  // Un emoji personnalisé Discord (`<:nom:id>`) est accepté tel quel.
  if (/^<a?:\w{2,32}:\d{17,20}>$/.test(trimmed)) return true;

  const graphemes = [...new Intl.Segmenter('fr', { granularity: 'grapheme' }).segment(trimmed)];
  if (graphemes.length !== 1) return false;

  return /\p{Extended_Pictographic}/u.test(trimmed);
}

/**
 * Valide une modification de fiche de guilde, pour le chef comme pour le dashboard.
 *
 * Renvoie seulement les champs à écrire : un champ omis n'est pas touché.
 */
export async function prepareGuildEdit(
  guildId: string,
  rpgGuild: { id: string; name: string },
  edit: GuildEdit,
): Promise<{ name?: string; description?: string | null; emoji?: string }> {
  const data: { name?: string; description?: string | null; emoji?: string } = {};

  if (edit.name !== undefined) {
    const cleanName = edit.name.trim();
    if (cleanName.length < RPG_GUILD_NAME_MIN || cleanName.length > RPG_GUILD_NAME_MAX) {
      throw new LocalizedError((locale) => m.rpg_err_guild_name_length({ min: RPG_GUILD_NAME_MIN, max: RPG_GUILD_NAME_MAX }, { locale }));
    }

    if (cleanName.toLowerCase() !== rpgGuild.name.toLowerCase()) {
      // Même contrôle qu'à la création : l'unicité en base est sensible à la casse, la
      // recherche par nom ne l'est pas. Sans ça, « Les Loups » et « les loups »
      // coexisteraient et rejoindre l'une reviendrait à tomber sur l'autre.
      const twin = await prisma.rpgGuild.findFirst({
        where: { guildId, name: { equals: cleanName, mode: 'insensitive' }, id: { not: rpgGuild.id } },
      });
      if (twin) throw new LocalizedError((locale) => m.rpg_err_guild_name_taken({ name: twin.name }, { locale }));
    }

    data.name = cleanName;
  }

  if (edit.description !== undefined) {
    const cleanDescription = edit.description.trim();
    if (cleanDescription.length > RPG_GUILD_DESCRIPTION_MAX) {
      throw new LocalizedError((locale) => m.rpg_err_guild_description_length({ max: RPG_GUILD_DESCRIPTION_MAX }, { locale }));
    }
    data.description = cleanDescription || null;
  }

  if (edit.emoji !== undefined && edit.emoji.trim().length > 0) {
    const cleanEmoji = edit.emoji.trim();
    if (!isSingleEmoji(cleanEmoji)) {
      throw new LocalizedError((locale) => m.rpg_err_guild_emoji({}, { locale }));
    }
    data.emoji = cleanEmoji;
  }

  return data;
}
