/**
 * Transfert d'un ticket vers un autre type (une autre équipe) : le salon change de
 * catégorie, ses accès passent du staff d'origine à celui du nouveau type, la prise
 * en charge est libérée, la nouvelle équipe est prévenue et l'opération est journalisée.
 * Partagé par `/ticket move` et le dashboard.
 */

export const TRANSFER_REASON_MAX_LENGTH = 300;
