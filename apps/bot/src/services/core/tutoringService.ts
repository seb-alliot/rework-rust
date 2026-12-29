import prisma from '../../utils/db.js';

/**
 * Service de gestion du tutorat
 */

export const getTutoringConfig = async (guildId: string) => {
  let config = await prisma.tutoringConfig.findUnique({
    where: { guildId }
  });

  if (!config) {
    config = await prisma.tutoringConfig.create({
      data: { guildId }
    });
  }

  return config;
};

