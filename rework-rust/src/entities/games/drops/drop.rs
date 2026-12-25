use runique::prelude::*;

// Un drop posé dans un salon, et son état de ramassage.
//
// Le montant est tiré à la publication et recopié sur chaque ramassage : c'est
// le chiffre annoncé dans le message, il ne doit pas bouger si l'administrateur
// change la fourchette entre l'apparition et le clic.
model! {
    Drop,
    table: "drops",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        config_id: Pk [required],

        // Recopiés depuis la config : un drop reste lisible même si le type est
        // éteint ou reconfiguré après coup.
        kind: text [required, column: "type"],
        // Objet tiré, pour un drop d'objet. Le tirage se fait à la publication : le
        // message annonce une pièce précise, elle ne peut pas changer d'ici au clic.
        item_id: text [nullable],
        // FIRST | RACE | WINDOW
        mode: text [required],

        channel_id: text [required],
        message_id: text [nullable],

        amount: int [required],
        // Drop jackpot : `amount` est déjà multiplié, le drapeau sert à l'annonce
        // et à l'historique.
        jackpot: bool [default: false],
        // Ramassages autorisés. `0` = sans limite (mode fenêtre, borné par le temps).
        max_claims: int [default: 1],
        // Compteur incrémenté par une écriture conditionnelle : c'est lui qui
        // empêche deux clics simultanés de dépasser le nombre de gagnants.
        claim_count: int [default: 0],

        expires_at: timestamp [required],
        // Posée dès que le drop ne peut plus être ramassé (complet ou expiré), pour
        // que le balayage sache quels messages restent à clore.
        closed_at: timestamp [nullable],
        // Délai avant suppression du message, en minutes, recopié du serveur à la
        // publication. `0` = le message reste. Recopié plutôt que relu : régler
        // l'option ne doit pas emporter les messages des drops déjà publiés.
        delete_after_minutes: int [default: 0],

        created_at: timestamp [auto_now],

        // Balayage des drops arrivés à échéance.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "drops_guildId_fkey",
        belongs_to: DropConfig via config_id [cascade, cascade] as "drops_configId_fkey",
        has_many: DropClaim via drop_id as claims,
    },
    meta: {
        indexes: [
            (closed_at, expires_at) as "drops_closedAt_expiresAt_idx",
            (guild_id, created_at) as "drops_guildId_createdAt_idx",
        ],
    },
}
