use runique::prelude::*;

// Hash d'images d'arnaques connues. Alimenté automatiquement quand un membre
// piégé par le honeypot poste une image, ou manuellement par le staff.
model! {
    ScamImageHash,
    table: "scam_image_hashes",
    columns: camelCase,
    pk: id => Pk,
    {
        // null = hash global (partagé entre tous les serveurs)
        guild_id: text [nullable],

        // SHA-256 des octets de l'image
        hash: text [required],
        // Empreinte perceptuelle (dHash 64 bits, hexadécimal). Le SHA-256 casse dès
        // qu'un pixel change ou que l'image est recompressée ; le dHash survit à la
        // recompression et au recadrage léger, ce qui est exactement le mode de
        // diffusion des captures d'arnaque.
        phash: text [nullable],
        filename: text [nullable],
        // HONEYPOT | MANUAL | OCR | VARIANT | REVIEW | DISMISSED | SEED (catalogue d'amorce livré avec le bot)
        source: text [default: "HONEYPOT"],
        // userId du membre à l'origine (auteur du scam ou staff)
        added_by: text [nullable],

        // Texte lu dans l'image (OCR local), normalisé. Une capture photographiée ou
        // recadrée échappe au hash, mais son texte (« Withdrawal Success », nom de
        // domaine, code promo) reste identique : c'est ce qui sert de jeu d'exemples.
        ocr_text: text [nullable],

        // Empreinte Kotbo Vision v2 (cf. imageForensics.fingerprintImage) : dHash
        // horizontal et vertical + pHash DCT, sur l'image débarrassée de ses bords et
        // sur son centre. Absente des entrées antérieures, qui retombent sur phash.
        fingerprint: text [nullable],
        // Vignette JPEG (data URL) pour le catalogue du dashboard. Les URL Discord
        // expirent : sans elle, une liste serait une colonne de hash illisibles.
        thumb: text [nullable],
        // Liste personnalisée ; null = catalogue de détection (honeypot, global).
        list_id: Pk [nullable],
        // Variante apprise d'une autre entrée (même image recadrée, recompressée).
        parent_id: text [nullable],
        // BLOCKED = interdite ; ALLOWED = écartée par le staff, ne plus signaler.
        status: text [default: "BLOCKED"],
        hits: int [default: 0],
        last_seen_at: timestamp [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "scam_image_hashes_guildId_fkey",
        belongs_to: VisionList via list_id [cascade, cascade] as "scam_image_hashes_listId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, hash) as "scam_image_hashes_guildId_hash_key",
        ],
        indexes: [
            (hash) as "scam_image_hashes_hash_idx",
            (guild_id, phash) as "scam_image_hashes_guildId_phash_idx",
            (list_id) as "scam_image_hashes_listId_idx",
        ],
    },
}
