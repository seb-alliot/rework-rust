/** Fermeture d'un formulaire à une date ou à un nombre de réponses, posée par le bot Rust. */
export type FormClosure = 'DATE' | 'FULL';

const FORM_CLOSURES: readonly string[] = ['DATE', 'FULL'] satisfies FormClosure[];

/** Vrai quand la fermeture vient de la date ou du nombre de réponses, pas du staff ni du recrutement. */
export function isFormClosure(reason: string | null): reason is FormClosure {
  return reason !== null && FORM_CLOSURES.includes(reason);
}
