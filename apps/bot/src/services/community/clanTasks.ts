/**
 * Opérations de masse sur les clans : une seule à la fois par serveur, qu'elle
 * parte d'une commande (ici) ou du site (voir `serverTasks.ts`).
 */
import { forgetServerTask, serverTaskElsewhere, showServerTask, type ServerTask } from '../system/serverTasks.js';

const FAMILY = 'clans';

export type ClanTaskType = 'distribute' | 'clear' | 'dedupe' | 'rebalance';
export type ClanTask = { type: ClanTaskType; processed: number; total: number };

/** Avancement des tâches de ce processus, recopié dans Redis à chaque écriture. */
class ClanTasks extends Map<string, ClanTask> {
  override set(guildId: string, task: ClanTask): this {
    super.set(guildId, task);
    void showServerTask(FAMILY, guildId, task);
    return this;
  }

  override delete(guildId: string): boolean {
    const removed = super.delete(guildId);
    if (removed) void forgetServerTask(FAMILY, guildId);
    return removed;
  }

  /**
   * Réserve le serveur, ou refuse si une tâche y tourne déjà. La place est prise
   * ici avant le premier `await` : deux clics rapprochés ne passent pas tous les deux.
   */
  async claim(guildId: string, type: ClanTaskType): Promise<void> {
    const here = this.get(guildId);
    if (here) throw busyTaskError(here);
    const task: ClanTask = { type, processed: 0, total: 0 };
    super.set(guildId, task);

    const elsewhere = await serverTaskElsewhere(FAMILY, guildId);
    if (elsewhere) {
      super.delete(guildId);
      throw busyTaskError(elsewhere);
    }
    this.set(guildId, task);
  }
}

export const clanTasks = new ClanTasks();

/**
 * Refus d'une opération de masse quand une autre tourne déjà.
 *
 * Le message nomme la tâche en cours et son avancement : sans ça, un refus sec
 * ressemble à une panne, alors qu'il suffit d'attendre.
 */
function busyTaskError(task: ServerTask): Error {
  const label = task.type === 'distribute' ? 'la distribution des clans'
    : task.type === 'dedupe' ? 'le nettoyage des clans multiples'
      : task.type === 'rebalance' ? 'le rééquilibrage des clans'
        : 'le retrait des rôles de clan';
  const progress = task.total > 0 ? ` (${task.processed}/${task.total})` : '';

  return new Error(
    `Impossible de lancer cette opération : ${label}${progress} est encore en cours sur ce serveur. `
    + 'Sa progression est affichée sur le Dashboard, réessayez une fois terminée.'
  );
}
