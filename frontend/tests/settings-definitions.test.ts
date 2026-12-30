import { describe, it, expect } from 'vitest';
import { APP_SHORTCUTS } from '../src/app/core/models/app-shortcuts.model';
import { DEFAULT_SETTINGS } from '../src/app/core/models/settings.model';
import { translate } from '../src/app/core/i18n/translate';
import { Translator } from '../src/app/core/i18n/translate';
import { SETTINGS_AREAS, areaOfCategory, sectionsOfArea } from '../src/app/features/settings/settings-areas';
import { SETTING_DEFINITIONS, definitionsForPlatform, definitionsInEffect, filterSettings, groupByCategory, searchableDefinitions, settingOptions, settingTitle } from '../src/app/features/settings/settings-definitions';

const en: Translator = (key, params) => translate('en', key, params);
const fr: Translator = (key, params) => translate('fr', key, params);

describe('filterSettings', () => {
  it('returns everything for an empty query', () => {
    expect(filterSettings(SETTING_DEFINITIONS, '   ', en)).toEqual(SETTING_DEFINITIONS);
  });

  it('matches title, description and category, case-insensitively', () => {
    expect(filterSettings(SETTING_DEFINITIONS, 'WIDTH', en).map(d => d.key)).toEqual(['overlayWidth', 'shortcut:layout.toggle']);
    expect(filterSettings(SETTING_DEFINITIONS, 'tray', en).map(d => d.key)).toContain('launchAtStartup');
    expect(filterSettings(SETTING_DEFINITIONS, 'global shortcut', en).map(d => d.key)).toEqual(['globalShortcut', 'shortcutMode']);
  });

  it('requires every word to match', () => {
    expect(filterSettings(SETTING_DEFINITIONS, 'overlay startup', en)).toEqual([]);
  });

  it('filters on the translated texts', () => {
    expect(filterSettings(SETTING_DEFINITIONS, 'largeur', fr).map(d => d.key)).toContain('overlayWidth');
    expect(filterSettings(SETTING_DEFINITIONS, 'largeur', en)).toEqual([]);
    expect(filterSettings(SETTING_DEFINITIONS, 'raccourci global', fr).map(d => d.key)).toEqual(expect.arrayContaining(['globalShortcut', 'shortcutMode']));
  });
});

describe('filterSettings on accents and shortcuts', () => {
  it('ignores the accents, in the query as in the texts', () => {
    const expected = filterSettings(SETTING_DEFINITIONS, 'thème', fr).map(d => d.key);
    expect(expected).toContain('theme');
    expect(filterSettings(SETTING_DEFINITIONS, 'THEME', fr).map(d => d.key)).toEqual(expect.arrayContaining(expected));
  });

  it('finds the in-app shortcuts by the name of their area', () => {
    const found = filterSettings(SETTING_DEFINITIONS, 'raccourcis', fr).filter(d => d.shortcutId);
    expect(found).toHaveLength(APP_SHORTCUTS.length);
  });
});

describe('definitionsInEffect', () => {
  const keysWith = (patch: Partial<typeof DEFAULT_SETTINGS>): string[] =>
    definitionsInEffect(SETTING_DEFINITIONS, { ...DEFAULT_SETTINGS, ...patch }).map(d => d.key);

  it('shows the allowed sites only with the allow list, in the search too', () => {
    const searchable = (remoteImages: 'all' | 'allowList'): string[] =>
      searchableDefinitions(SETTING_DEFINITIONS, { ...DEFAULT_SETTINGS, remoteImages }).map(d => d.key);

    expect(keysWith({ remoteImages: 'all' })).not.toContain('remoteImagesAllowed');
    expect(keysWith({ remoteImages: 'none' })).not.toContain('remoteImagesAllowed');
    expect(keysWith({ remoteImages: 'allowList' })).toContain('remoteImagesAllowed');
    expect(searchable('all')).not.toContain('remoteImagesAllowed');
    expect(searchable('all')).toContain('mcpPort');
    expect(searchable('allowList')).toContain('remoteImagesAllowed');
  });

  it('shows the preferred themes only when the theme follows the system', () => {
    expect(keysWith({ theme: 'system' })).toEqual(expect.arrayContaining(['preferredDarkTheme', 'preferredLightTheme']));
    expect(keysWith({ theme: 'dark' })).not.toContain('preferredDarkTheme');
    expect(keysWith({ theme: 'dark' })).not.toContain('preferredLightTheme');
  });

  it('shows the details of the formatting bar and of the MCP server only when they are on', () => {
    expect(keysWith({ formattingBarEnabled: true, mcpEnabled: true })).toEqual(expect.arrayContaining(['formattingBarPosition', 'mcpPort']));
    const off = keysWith({ formattingBarEnabled: false, mcpEnabled: false });
    expect(off).toEqual(expect.arrayContaining(['formattingBarEnabled', 'mcpEnabled']));
    expect(off.filter(key => ['formattingBarMode', 'formattingBarStyle', 'formattingBarPosition', 'mcpPort', 'mcpToken', 'mcpConnection'].includes(key))).toEqual([]);
  });
});

describe('SETTINGS_AREAS', () => {
  it('shows every setting once', () => {
    const shown = SETTINGS_AREAS.flatMap(area => sectionsOfArea(area, SETTING_DEFINITIONS, en)).flatMap(s => s.settings.map(d => d.key));
    expect(shown.sort()).toEqual(SETTING_DEFINITIONS.map(d => d.key).sort());
  });

  it('keeps the order of the categories of the area and leaves out the empty ones', () => {
    const connections = areaOfCategory('settings.category.mcp');
    expect(connections?.id).toBe('connections');
    expect(sectionsOfArea(connections!, SETTING_DEFINITIONS, en).map(s => s.category)).toEqual(['Sync', 'Collections', 'AI (MCP)']);
    expect(sectionsOfArea(connections!, filterSettings(SETTING_DEFINITIONS, 'mcp port', en), en).map(s => s.category)).toEqual(['AI (MCP)']);
  });

  it('knows no area for an unknown category', () => {
    expect(areaOfCategory('nope')).toBeNull();
  });
});

describe('groupByCategory', () => {
  it('groups by category in declaration order', () => {
    const sections = groupByCategory(SETTING_DEFINITIONS, en);
    expect(sections.map(s => s.category)).toEqual(['General', 'Security', 'Appearance', 'Editor', 'Formatting Bar', 'Collections', 'Global Shortcut', 'Quick Note Overlay', 'AI (MCP)', 'Sync', 'Application', 'View', 'Editor', 'Tabs']);
    expect(sections[7]?.settings.map(d => d.key)).toEqual(['overlayWidth', 'overlayHeight', 'enterToSend']);
    expect(sections[9]?.settings.map(d => d.key)).toEqual(['syncStatus', 'syncDeviceName', 'syncPaused', 'syncScreen', 'receivedCollectionsFolder', 'syncPort']);
  });

  it('groups on the translated category names', () => {
    expect(groupByCategory(SETTING_DEFINITIONS, fr).slice(0, 2).map(s => s.category)).toEqual(['Général', 'Sécurité']);
  });

  it('returns no section for no setting', () => {
    expect(groupByCategory([], en)).toEqual([]);
  });
});

describe('SETTING_DEFINITIONS', () => {
  it('starts with the language setting, whose options are never translated', () => {
    const language = SETTING_DEFINITIONS[0];
    expect(language?.key).toBe('language');
    expect(language?.categoryKey).toBe('settings.category.general');
    expect(settingOptions(language!, fr)).toEqual([{ value: 'en', label: 'English' }, { value: 'fr', label: 'Français' }]);
  });

  it('translates titles, with parameters for the numbered shortcuts', () => {
    const goto = SETTING_DEFINITIONS.find(d => d.shortcutId === 'tab.goto.3');
    expect(settingTitle(goto!, en)).toBe('Go To Tab 3');
    expect(settingTitle(goto!, fr)).toBe("Aller à l'onglet 3");
  });

  it('only references existing settings, each once', () => {
    const keys = SETTING_DEFINITIONS.map(d => d.key);
    expect(new Set(keys).size).toBe(keys.length);
    SETTING_DEFINITIONS.filter(d => !d.shortcutId && !d.panel).forEach(d => expect(d.key in DEFAULT_SETTINGS).toBe(true));
  });

  it('groups the MCP server settings, the token and the client setup being shown only', () => {
    const mcp = groupByCategory(SETTING_DEFINITIONS, en).find(s => s.categoryKey === 'settings.category.mcp');
    expect(mcp?.settings.map(d => d.key)).toEqual(['mcpEnabled', 'mcpPort', 'mcpToken', 'mcpConnection']);
    expect(mcp?.settings.filter(d => d.fixed).map(d => d.key)).toEqual(['mcpToken', 'mcpConnection']);
    expect(filterSettings(SETTING_DEFINITIONS, 'claude', en).map(d => d.key)).toEqual(['mcpEnabled', 'mcpConnection']);
  });

  it('shows the menu bar icon setting on macOS only', () => {
    const keysOn = (platform: 'mac' | 'windows') => definitionsForPlatform(SETTING_DEFINITIONS, platform).map(d => d.key);
    expect(keysOn('mac')).toContain('showMenuBarIcon');
    expect(keysOn('windows')).not.toContain('showMenuBarIcon');
    expect(keysOn('windows')).toEqual(SETTING_DEFINITIONS.filter(d => d.key !== 'showMenuBarIcon').map(d => d.key));
  });

  it('lists every rebindable shortcut', () => {
    const ids = SETTING_DEFINITIONS.filter(d => d.shortcutId).map(d => d.shortcutId);
    expect(ids).toEqual(APP_SHORTCUTS.map(s => s.id));
  });
});
