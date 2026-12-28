import { createHash, randomBytes } from 'node:crypto';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';

// ============================================================================
// API KEY GENERATION
// ============================================================================

interface CreateAPIKeyResult {
  apiKey: string;
  displayKey: string;
  keyHash: string;
}

export function generateAPIKey(): CreateAPIKeyResult {
  // Generate a 32-byte (256-bit) random key
  const rawKey = randomBytes(32).toString('hex');
  
  // Create display key (first 4 + last 4 chars)
  const displayKey = `${rawKey.slice(0, 4)}...${rawKey.slice(-4)}`;
  
  // Create SHA256 hash for storage
  const keyHash = createHash('sha256').update(rawKey).digest('hex');
  
  return {
    apiKey: rawKey,
    displayKey,
    keyHash,
  };
}

export async function createRecruitmentAPIKey(
  guildId: string,
  createdByUserId: string,
  name: string = 'Recruitment Form API Key'
): Promise<{ id: string; apiKey: string; displayKey: string }> {
  const { apiKey, displayKey, keyHash } = generateAPIKey();

  const record = await prisma.aPIKey.create({
    data: {
      guildId,
      createdByUserId,
      keyHash,
      displayKey,
      name,
      permissions: ['recruitment:submit', 'recruitment:webhook'],
      isActive: true,
    },
  });

  logger.success('RecruitmentForm', `API Key created for guild ${guildId}: ${displayKey}`);

  return { id: record.id, apiKey, displayKey };
}

export async function verifyAPIKey(apiKey: string, guildId: string): Promise<boolean> {
  const keyHash = createHash('sha256').update(apiKey).digest('hex');
  
  const keyRecord = await prisma.aPIKey.findFirst({
    where: {
      keyHash,
      guildId,
      isActive: true,
    },
  });
  
  if (!keyRecord) return false;
  
  // Update last used timestamp
  await prisma.aPIKey.update({
    where: { id: keyRecord.id },
    data: { lastUsedAt: new Date() },
  });
  
  return true;
}

// ============================================================================
// FORM STRUCTURE TYPES
// ============================================================================

export type FormFieldType = 
  | 'short_text'
  | 'paragraph'
  | 'multiple_choice'
  | 'checkboxes'
  | 'dropdown'
  | 'email'
  | 'number'
  | 'date';

export interface FormField {
  id: string;
  type: FormFieldType;
  label: string;
  description?: string;
  required: boolean;
  options?: string[]; // For multiple_choice, checkboxes, dropdown
  validation?: {
    min?: number;
    max?: number;
    pattern?: string;
  };
}

// ============================================================================
// FORM MANAGEMENT
// ============================================================================

// ============================================================================
// GOOGLE APPS SCRIPT GENERATOR
// ============================================================================

// ============================================================================
// FORM TEMPLATE GENERATORS
// ============================================================================
