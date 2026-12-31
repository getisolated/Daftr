import { AppSettings } from '../models/settings.model';

type ImageSettings = Pick<AppSettings, 'remoteImages' | 'remoteImagesAllowed'>;

/**
 * Images that never leave the machine: icons and QR codes of the app (`data:`), images of the collections
 * (`collection-file`, served as `http://collection-file.localhost` on Windows).
 */
const LOCAL_SOURCES = ["'self'", 'data:', 'blob:', 'tauri:', 'collection-file:', 'http://collection-file.localhost'];

/** CSP sources of the images these settings allow; `null` = no restriction. */
export function imageSources(settings: ImageSettings): string[] | null {
  switch (settings.remoteImages) {
    case 'all':
      return null;
    case 'none':
      return LOCAL_SOURCES;
    case 'allowList':
      // Both schemes are spelled out: without one, a site only matches the scheme of the page (`tauri:` on macOS)
      return [...LOCAL_SOURCES, ...settings.remoteImagesAllowed.flatMap(site => [`https://${site}`, `http://${site}`])];
  }
}

/** Content of a Content-Security-Policy that only restricts the images. */
export function imagePolicy(sources: readonly string[]): string {
  return `img-src ${sources.join(' ')}`;
}

/**
 * A page obeys all the policies it received and never forgets one: true when one of `applied` refuses something
 * `wanted` allows, which only a reload can undo.
 */
export function isPolicyTooStrict(applied: readonly (readonly string[])[], wanted: readonly string[] | null): boolean {
  return applied.some(policy => wanted === null || wanted.some(source => !policy.includes(source)));
}
