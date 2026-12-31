
export function parseSessionRoute(customId: string): { type: string; sessionId: string } | null {
  if (!customId.startsWith('session:')) return null;
  const parts = customId.split(':');
  if (parts.length < 3) return null;
  return { type: parts[1], sessionId: parts[2] };
}

export function parseMeetingRoute(customId: string): { meetingId: string; status: string } | null {
  if (!customId.startsWith('meeting:')) return null;
  const parts = customId.split(':');
  if (parts.length < 3) return null;
  return { meetingId: parts[1], status: parts[2] };
}

export function parseMeetingExcuseModal(customId: string): string | null {
  if (!customId.startsWith('meeting_excuse_modal:')) return null;
  return customId.split(':')[1] ?? null;
}

export function parseRecruitExcuseModal(customId: string): string | null {
  if (!customId.startsWith('recruit_excuse_modal:')) return null;
  return customId.split(':')[1] ?? null;
}

export function parseConfigRoute(customId: string): string | null {
  if (!customId.startsWith('cfg:')) return null;
  return customId.split(':')[2] ?? null;
}

export function parseModalSessionId(customId: string, expectedPrefix: string): string | null {
  if (!customId.startsWith(expectedPrefix)) return null;
  return customId.split(':')[3] ?? null;
}

export function parseEventQuizRoute(customId: string): { questionId: string; optionIndex?: number } | null {
  if (customId.startsWith('event-quiz-answer:')) {
    const parts = customId.split(':');
    return { questionId: parts[1], optionIndex: parseInt(parts[2], 10) };
  }
  if (customId.startsWith('event-quiz-select:')) {
    const parts = customId.split(':');
    return { questionId: parts[1] };
  }
  return null;
}

export function parseEventResultRoute(customId: string): { eventId: string; page: number } | null {
  if (!customId.startsWith('event-result-page:')) return null;
  const parts = customId.split(':');
  if (parts.length < 3) return null;
  return { eventId: parts[1], page: parseInt(parts[2], 10) };
}
