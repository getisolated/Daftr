import { describe, it, expect } from 'vitest';
import { bumpImageRevisions, imageRevision, reloadImages, versionedImageUrl } from '../src/app/core/utils/collection-images.util';

const served = (path: string): string => `http://collection-file.localhost/${encodeURIComponent(`C:\\repo\n${path}`)}`;

function image(src: string) {
  const attributes = new Map([['src', src]]);
  let loads = 0;
  return {
    getAttribute: (name: string) => attributes.get(name) ?? null,
    setAttribute: (name: string, value: string) => {
      attributes.set(name, value);
      loads++;
    },
    loads: () => loads,
  };
}

describe('imageRevision', () => {
  it('follows the image and the folders holding it, whatever the case or Unicode form', () => {
    const first = bumpImageRevisions(undefined, ['PA/Fig\u00e9.jpg'], 1);

    expect(imageRevision(first, 'pa/fige\u0301.JPG')).toBe(1);
    expect(imageRevision(first, 'PA/other.jpg')).toBe(0);
    expect(imageRevision(bumpImageRevisions(first, ['PA'], 2), 'PA/other.jpg')).toBe(2);
    expect(imageRevision(bumpImageRevisions(first, [''], 3), 'x.png')).toBe(3);
    expect(imageRevision(undefined, 'x.png')).toBe(0);
  });

  it('gives a new address only to a changed image', () => {
    expect(versionedImageUrl('u', 0)).toBe('u');
    expect(versionedImageUrl('u?v=1', 2)).toBe('u?v=2');
  });
});

describe('reloadImages', () => {
  it('loads again the changed images only, once', () => {
    const changed = image(served('PA/2020_fig.jpg'));
    const untouched = image(served('PA/other.jpg'));
    const remote = image('https://x.dev/PA/2020_fig.jpg');
    const revisions = bumpImageRevisions(undefined, ['PA/2020_fig.jpg'], 4);

    reloadImages([changed, untouched, remote], revisions);
    reloadImages([changed, untouched, remote], revisions);

    expect(changed.getAttribute('src')).toBe(`${served('PA/2020_fig.jpg')}?v=4`);
    expect([changed.loads(), untouched.loads(), remote.loads()]).toEqual([1, 0, 0]);
  });

  it('reads the macOS form of the protocol too', () => {
    const changed = image(`collection-file://localhost/${encodeURIComponent('/repo\nfig.png')}?v=1`);

    reloadImages([changed], bumpImageRevisions(undefined, ['fig.png'], 2));

    expect(changed.getAttribute('src')).toBe(`collection-file://localhost/${encodeURIComponent('/repo\nfig.png')}?v=2`);
  });
});
