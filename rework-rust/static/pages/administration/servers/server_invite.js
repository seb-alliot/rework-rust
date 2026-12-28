// Opens an invitation to a server, once the bot made it.
document.addEventListener('kotbo:invited', ({ detail }) => window.open(detail.url, '_blank', 'noopener'));
