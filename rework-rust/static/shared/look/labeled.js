// `label: value`, with the space French puts before the colon. The server does the
// same with `common_colon`.
export const COLON = document.documentElement.lang === 'fr' ? ' :' : ':';

export const labeled = (label, value) => `${label}${COLON} ${value}`;
