import { describe, expect, test } from 'bun:test';
import { isPrivateAddress, assertWebhookUrlShape } from '../../services/integrations/outgoingWebhookSecurity.js';

describe('corrections relevées par le portage', () => {

  test('seules les plages réservées de 192.0.x.x sont refusées', () => {
    expect(isPrivateAddress('192.0.0.8')).toBe(true);
    expect(isPrivateAddress('192.0.2.1')).toBe(true);
    expect(isPrivateAddress('192.0.78.9')).toBe(false);
  });

  test('localhost avec un point final est refusé', () => {
    expect(() => assertWebhookUrlShape('https://localhost./x')).toThrow();
  });
});
