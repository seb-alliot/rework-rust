use runique::prelude::*;

// Code de parrainage d'un utilisateur Discord, créé à la première visite de
// la page Facturation. Le serveur qui le saisit à sa première souscription
// a l'essai gratuit et une remise sur sa première facture.
model! {
    ReferralCode,
    table: "referral_codes",
    columns: camelCase,
    pk: code => Pk,
    {
        discord_user_id: text [required, unique],
        created_at: timestamp [auto_now],
    },
}
