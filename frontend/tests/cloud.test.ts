import { describe, expect, it } from 'vitest';
import type { CloudStatus } from '../src/app/core/models/cloud.model';
import type { Folder } from '../src/app/core/models/folder.model';
import { cloudCrossings, cloudErrorMessage, cloudIndicator, isCloudFolder, recoveryKeyLines } from '../src/app/core/utils/cloud.util';

const status = (changes: Partial<CloudStatus>): CloudStatus => ({ state: 'upToDate', reason: null, tooLarge: 0, unreadable: false, ...changes });

const folder = (id: number, parentId: number | null, isCloud: boolean): Folder => ({
  id, uuid: `folder-${id}`, name: `F${id}`, parentId, createdAt: '', isDefault: false, isCloud, isCloudRoot: isCloud && parentId === null, sortOrder: null, color: null,
});

// Cloud(1) > Trips(2) | Work(3)
const FOLDERS = [folder(1, null, true), folder(2, 1, true), folder(3, null, false)];
const NOTES = [
  { id: 10, title: 'a', folderId: 2, sortOrder: null },
  { id: 11, title: 'b', folderId: 3, sortOrder: null },
  { id: 12, title: 'c', folderId: null, sortOrder: null },
];

describe('cloudErrorMessage', () => {
  it('translates the stable keys and keeps the text of an unknown cause', () => {
    expect(cloudErrorMessage(new Error('quota_exceeded'), 'en')).toContain('no space left');
    expect(cloudErrorMessage(new Error('invalid server address'), 'fr')).toContain('https://');
    expect(cloudErrorMessage('boom', 'en')).toBe('The cloud failed: boom');
  });
});

describe('cloudIndicator', () => {
  it('shows nothing without cloud', () => {
    expect(cloudIndicator(null, 'en')).toBeNull();
  });

  it('explains an error', () => {
    const shown = cloudIndicator(status({ state: 'error', reason: 'unauthorized' }), 'en');

    expect(shown?.tone).toBe('error');
    expect(shown?.detail).toContain('revoked');
  });

  it('does not call "up to date" fine when notes stay behind', () => {
    expect(cloudIndicator(status({}), 'en')).toEqual({ tone: 'ok', label: 'Up to date', detail: null });
    expect(cloudIndicator(status({ tooLarge: 2 }), 'en')).toMatchObject({ tone: 'warning', detail: expect.stringContaining('2 notes') });
    expect(cloudIndicator(status({ unreadable: true }), 'en')?.tone).toBe('warning');
  });
});

describe('recoveryKeyLines', () => {
  it('splits the 14 groups in two lines without losing any', () => {
    const key = Array.from({ length: 14 }, (_, index) => `A${String(index).padStart(3, '0')}`).join('-');
    const lines = recoveryKeyLines(key);

    expect(lines).toHaveLength(2);
    expect(lines.join('-')).toBe(key);
  });
});

describe('moves in and out of the cloud', () => {
  it('treats the root and an unknown folder as local', () => {
    expect(isCloudFolder(FOLDERS, 2)).toBe(true);
    expect(isCloudFolder(FOLDERS, null)).toBe(false);
    expect(isCloudFolder(FOLDERS, 99)).toBe(false);
  });

  it('keeps only what changes side', () => {
    const items = [{ kind: 'note', id: 10 }, { kind: 'note', id: 11 }, { kind: 'note', id: 12 }, { kind: 'folder', id: 2 }] as const;

    expect(cloudCrossings(items, 1, FOLDERS, NOTES)).toEqual([items[1], items[2]]);
    expect(cloudCrossings(items, null, FOLDERS, NOTES)).toEqual([items[0], items[3]]);
    expect(cloudCrossings([items[0]], 1, FOLDERS, NOTES)).toEqual([]);
  });
});
