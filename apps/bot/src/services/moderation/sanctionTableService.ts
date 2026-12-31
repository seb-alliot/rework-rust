import { SanctionType } from '@prisma/client';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';

/**
 * Ensures default progressive sanction tables exist for a guild.
 */
export async function getOrCreateDefaultTables(guildId: string) {
  const existingCount = await prisma.sanctionTable.count({
    where: { guildId },
  });

  if (existingCount > 0) {
    return;
  }

  logger.info('Sanctions', `Initialisation des tables de sanctions par défaut pour le serveur ${guildId}`);

  // Create "Spam" table
  const spamTable = await prisma.sanctionTable.create({
    data: {
      guildId,
      name: 'Spam',
    },
  });

  await prisma.sanctionTier.createMany({
    data: [
      { tableId: spamTable.id, level: 1, action: SanctionType.WARN, customReason: 'Avertissement automatique pour Spam' },
      { tableId: spamTable.id, level: 2, action: SanctionType.TIMEOUT, durationSeconds: 3600, customReason: 'Spam excessif (Timeout 1h)' },
      { tableId: spamTable.id, level: 3, action: SanctionType.TIMEOUT, durationSeconds: 86400, customReason: 'Récidive de Spam (Timeout 24h)' },
      { tableId: spamTable.id, level: 4, action: SanctionType.KICK, customReason: 'Spam persistant après avertissements' },
      { tableId: spamTable.id, level: 5, action: SanctionType.BAN, customReason: 'Bannissement pour Spam' },
    ],
  });

  // Create "Insultes" table
  const insultsTable = await prisma.sanctionTable.create({
    data: {
      guildId,
      name: 'Insultes',
    },
  });

  await prisma.sanctionTier.createMany({
    data: [
      { tableId: insultsTable.id, level: 1, action: SanctionType.WARN, customReason: 'Avertissement pour langage inapproprié / insultes' },
      { tableId: insultsTable.id, level: 2, action: SanctionType.TIMEOUT, durationSeconds: 43200, customReason: 'Insultes / langage agressif (Timeout 12h)' },
      { tableId: insultsTable.id, level: 3, action: SanctionType.TIMEOUT, durationSeconds: 259200, customReason: "Récidive d'insultes (Timeout 3 jours)" },
      { tableId: insultsTable.id, level: 4, action: SanctionType.KICK, customReason: 'Comportement toxique répété' },
      { tableId: insultsTable.id, level: 5, action: SanctionType.BAN, customReason: 'Bannissement définitif pour toxicité extrême' },
    ],
  });
}
