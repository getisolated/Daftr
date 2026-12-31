import { describe, expect, it } from 'vitest';
import type { AppCapabilitiesDto } from '../src/app/core/bindings/AppCapabilitiesDto';
import { noteExportMenu } from '../src/app/core/utils/export-menu.util';
import { isMobileUserAgent, previewLines } from '../src/app/core/utils/mobile.util';
import { SETTING_DEFINITIONS, definitionsForDevice } from '../src/app/features/settings/settings-definitions';

const every = (available: boolean): AppCapabilitiesDto => ({
  collections: available, export: available, updates: available, quickNote: available,
  launchAtStartup: available, mcp: available, windowControls: available,
});

describe('isMobileUserAgent', () => {
  it('recognizes phones and tablets, never a computer', () => {
    expect(isMobileUserAgent('Mozilla/5.0 (Linux; Android 12; M2101K9G) Mobile Safari/537.36')).toBe(true);
    expect(isMobileUserAgent('Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)')).toBe(true);
    expect(isMobileUserAgent('Mozilla/5.0 (Windows NT 10.0; Win64; x64)')).toBe(false);
    expect(isMobileUserAgent('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)')).toBe(false);
    expect(isMobileUserAgent('Mozilla/5.0 (X11; Linux x86_64)')).toBe(false);
  });
});

describe('previewLines', () => {
  it('keeps the first lines that say something', () => {
    expect(previewLines('\n# Titre\n\n  texte  \nsuite', 2)).toEqual(['# Titre', 'texte']);
    expect(previewLines('', 3)).toEqual([]);
  });
});

describe('definitionsForDevice', () => {
  it('leaves every setting on a computer, except those of a phone', () => {
    expect(definitionsForDevice(SETTING_DEFINITIONS, every(true), { mobile: false, compact: false })).toEqual(SETTING_DEFINITIONS.filter(def => !def.mobileOnly));
  });

  it('leaves out what a phone cannot do and what its layout ignores', () => {
    const keys = definitionsForDevice(SETTING_DEFINITIONS, every(false), { mobile: true, compact: true }).map(def => def.key);

    expect(keys).toEqual(expect.arrayContaining(['language', 'theme', 'wordWrap', 'syncDeviceName']));
    for (const key of ['autoUpdate', 'launchAtStartup', 'mcpEnabled', 'globalShortcut', 'collectionsExclude', 'formattingBarPosition']) {
      expect(keys).not.toContain(key);
    }
    expect(keys.some(key => key.startsWith('shortcut:'))).toBe(false);
  });
});

describe('noteExportMenu without file exports', () => {
  it('only offers the copy', () => {
    const t = ((key: string) => key) as Parameters<typeof noteExportMenu>[0];
    expect(noteExportMenu(t, true, false)).toMatchObject({ id: 'export:copy' });
  });
});
