// A new event of the prestige: `components/prestige/events.html`. Without a name,
// it takes that of its type.
document.addEventListener('kotbo:write', ({ target, detail }) => {
  if (target.id !== 'event-form') return;
  const type = target.elements.type.selectedOptions[0];
  detail.bodies = detail.bodies.map((body) => ({ ...body, name: body.name?.trim() || type.text }));
}, true);
