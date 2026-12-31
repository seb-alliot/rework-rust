import { describe, expect, test } from 'bun:test';
import type { Interaction } from 'discord.js';
import { applicationCommands, getCommandModuleKey } from '../../commands.js';
import { isLeftToRust } from '../../services/core/rustOwnership.js';

const leftToRust = (commandName: string) => isLeftToRust({ commandName } as unknown as Interaction, getCommandModuleKey(commandName));

describe('partage des commandes avec le bot Rust', () => {
  test('une commande a son code ici, ou elle est laissée à Rust, jamais les deux', () => {
    const wrong = applicationCommands
      .filter((command) => Boolean(command.execute) === leftToRust(command.data.name))
      .map((command) => command.data.name);
    expect(wrong).toEqual([]);
  });
});
