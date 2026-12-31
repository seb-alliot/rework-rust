import { describe, expect, test } from 'bun:test';
import { EmbedBuilder, } from 'discord.js';
import { renderLogPayload } from '../../utils/logFormat';

describe('formats de log', () => {
  const embed = () => new EmbedBuilder()
    .setTitle('🗑️ Message supprimé')
    .setAuthor({ name: 'modo' })
    .addFields({ name: 'Salon', value: '<#1>', inline: true }, { name: 'Contenu', value: 'ligne 1\nligne 2' });

  test('défaut : l’embed tel quel', () => {
    const e = embed();
    expect(renderLogPayload(e, 'default')).toEqual({ embeds: [e] });
  });

  test('encadré : les champs deviennent des blocs cités', () => {
    const { embeds } = renderLogPayload(embed(), 'framed');
    const data = embeds[0].toJSON();
    expect(data.fields ?? []).toHaveLength(0);
    expect(data.description).toContain('**Contenu**\n> ligne 1\n> ligne 2');
    expect(data.author?.name).toBe('modo');
  });

  test('compact : une ligne de texte, sans embed', () => {
    const { content, embeds } = renderLogPayload(embed(), 'compact');
    expect(embeds).toHaveLength(0);
    expect(content).toBe('**🗑️ Message supprimé** · par modo · Salon : <#1> · Contenu : ligne 1 ligne 2');
  });
});
