import { describe, expect, it } from 'vitest';
import { imagePolicy, imageSources, isPolicyTooStrict } from '../src/app/core/utils/image-policy.util';

const none = imageSources({ remoteImages: 'none', remoteImagesAllowed: ['example.com'] }) ?? [];
const allow = (...sites: string[]): string[] => imageSources({ remoteImages: 'allowList', remoteImagesAllowed: sites }) ?? [];

describe('imageSources', () => {
  it('does not restrict anything when every image is allowed', () => {
    expect(imageSources({ remoteImages: 'all', remoteImagesAllowed: ['example.com'] })).toBeNull();
  });

  it('keeps the local images, and no site, when none is allowed', () => {
    expect(none).toEqual(expect.arrayContaining(["'self'", 'data:', 'collection-file:', 'http://collection-file.localhost']));
    expect(imagePolicy(none)).not.toContain('example.com');
    expect(none).not.toContain('*');
  });

  it('adds the allowed sites with both schemes', () => {
    expect(allow('*.example.com')).toEqual([...none, 'https://*.example.com', 'http://*.example.com']);
  });
});

describe('isPolicyTooStrict', () => {
  it('needs a reload only to allow more than an applied policy', () => {
    expect(isPolicyTooStrict([], none)).toBe(false);
    expect(isPolicyTooStrict([allow('a.com', 'b.com')], allow('a.com'))).toBe(false);
    expect(isPolicyTooStrict([allow('a.com')], none)).toBe(false);
    expect(isPolicyTooStrict([allow('a.com')], allow('a.com', 'b.com'))).toBe(true);
    expect(isPolicyTooStrict([none], null)).toBe(true);
    // The strictest of the policies wins, whatever came first
    expect(isPolicyTooStrict([allow('a.com'), none], allow('a.com'))).toBe(true);
  });
});
