/**
 * Hands a text to the browser as a file to save, under a name: the UTF-8 bytes of the text and
 * nothing else. The text is one the page already read through the fetch API, so no address of
 * the service is ever in the page, and nothing is asked for a second time.
 */
export function saveFile(name: string, text: string): void {
  // No type a browser would open or rename: the name is the one of the package.
  const address = URL.createObjectURL(
    new Blob([text], { type: 'application/octet-stream' }),
  );
  const anchor = document.createElement('a');
  anchor.href = address;
  anchor.download = name;
  anchor.click();
  URL.revokeObjectURL(address);
}
