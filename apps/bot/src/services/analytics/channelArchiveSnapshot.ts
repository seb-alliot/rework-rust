/**
 * Permissions d'un salon figées au moment de son archivage. Les bitfields de
 * Discord sont des bigint, que le JSON ne sait pas porter : ils sont gardés en
 * texte et relus en nombres à la restauration.
 */

/** 0 : rôle, 1 : membre (OverwriteType de Discord). */
type OverwriteKind = 0 | 1;

export type ArchivedOverwrite = { id: string; type: OverwriteKind; allow: string; deny: string };
export type RestorableOverwrite = { id: string; type: OverwriteKind; allow: bigint; deny: bigint };

type LiveOverwrite = { id: string; type: number; allow: { bitfield: bigint }; deny: { bitfield: bigint } };

export function serializeOverwrites(overwrites: Iterable<LiveOverwrite>): ArchivedOverwrite[] {
  return [...overwrites].map((overwrite) => ({
    id: overwrite.id,
    type: overwrite.type as OverwriteKind,
    allow: overwrite.allow.bitfield.toString(),
    deny: overwrite.deny.bitfield.toString(),
  }));
}

