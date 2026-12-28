// Gives the member a file: one the browser wrote, or one read from the server.

/** `content`: a text, or a `Blob`, which has its own type. */
export function saveFile(name, content, type) {
  const file = content instanceof Blob ? content : new Blob([content], { type });
  const link = Object.assign(document.createElement('a'), { download: name, href: URL.createObjectURL(file) });
  link.click();
  // The browser reads it after the click.
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
}
