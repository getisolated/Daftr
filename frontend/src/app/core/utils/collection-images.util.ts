/** Images of one collection changed on disk: the revision of each changed path (image or folder, `''` for all). */
export type ImageRevisions = ReadonlyMap<string, number>;

/** The disk is case-insensitive, and macOS may report a name in another Unicode form than the one written. */
function pathKey(path: string): string {
  return path.normalize('NFC').toLowerCase();
}

export function bumpImageRevisions(previous: ImageRevisions | undefined, paths: readonly string[], revision: number): ImageRevisions {
  const next = new Map(previous);
  paths.forEach(path => next.set(pathKey(path), revision));
  return next;
}

/** Revision of an image: the last change of the image itself or of a folder holding it, 0 when never changed. */
export function imageRevision(revisions: ImageRevisions | undefined, path: string): number {
  if (!revisions) {
    return 0;
  }

  const segments = pathKey(path).split('/');
  const holders = segments.map((_, index) => segments.slice(0, index + 1).join('/'));
  return Math.max(0, ...['', ...holders].map(holder => revisions.get(holder) ?? 0));
}

/** A new address once the image changed: the webview keeps what it loaded (or failed to) for a known one. */
export function versionedImageUrl(url: string, revision: number): string {
  const base = url.split('?')[0] ?? url;
  return revision ? `${base}?v=${revision}` : base;
}

/** Path in its collection of the image served at `url` (see the `collection-file` protocol), `null` for any other. */
function collectionImagePath(url: string): string | null {
  if (!/^(http:\/\/collection-file\.|collection-file:)/.test(url)) {
    return null;
  }

  const encoded = new URL(url).pathname.slice(1);
  return decodeURIComponent(encoded).split('\n')[1] ?? null;
}

/** Points the images changed on disk to their new address: they load again, the rest of the page stays. */
export function reloadImages(images: Iterable<Pick<Element, 'getAttribute' | 'setAttribute'>>, revisions: ImageRevisions): void {
  for (const image of images) {
    const url = image.getAttribute('src') ?? '';
    const path = collectionImagePath(url);

    if (path === null) {
      continue;
    }

    const next = versionedImageUrl(url, imageRevision(revisions, path));

    if (next !== url) {
      image.setAttribute('src', next);
    }
  }
}
