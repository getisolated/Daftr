import { LANGUAGES } from '../../core/i18n/language.model';
import { TranslationParams, Translator } from '../../core/i18n/translate';
import { TranslationKey } from '../../core/i18n/translations';
import { APP_SHORTCUTS } from '../../core/models/app-shortcuts.model';
import { AppSettings } from '../../core/models/settings.model';
import { THEMES, ThemeKind } from '../../core/models/theme.model';
import { formatAccelerator } from '../../core/utils/accelerator.util';
import type { Platform } from '../../core/services/platform.service';

export type SettingControl =
  | 'checkbox' | 'number' | 'slider' | 'segmented' | 'theme' | 'shortcut' | 'list' | 'mcpToken' | 'mcpConnection'
  | 'updateCheck' | 'imagePolicy' | 'imageSites' | 'syncStatus' | 'syncDeviceName' | 'syncScreen' | 'receivedFolder';

/** Option of a choice setting ('segmented', 'theme'): a translated `labelKey`, or a literal `label` that is never translated (a language named in itself). */
export interface SettingOption {
  value: string;
  labelKey?: TranslationKey;
  label?: string;
}

export interface SettingDefinition {
  /** AppSettings key, or `shortcut:<id>` for a rebindable in-app shortcut. */
  key: string;
  /** Set for in-app shortcuts: the APP_SHORTCUTS id this entry rebinds. */
  shortcutId?: string;
  categoryKey: TranslationKey;
  titleKey: TranslationKey;
  titleParams?: TranslationParams;
  descriptionKey: TranslationKey;
  control: SettingControl;
  min?: number;
  max?: number;
  step?: number;
  options?: SettingOption[];
  /** Platforms where the setting applies; absent = every platform. */
  platforms?: Platform[];
  /** The setting only has an effect while another one holds this value: it is hidden the rest of the time. */
  dependsOn?: { key: keyof AppSettings; value: unknown };
  /** With `dependsOn`: the search does not show it either while it has no effect. */
  hiddenFromSearch?: boolean;
  /** Shown but never reset from here: the value belongs to the main process, or the entry has no value of its own. */
  fixed?: boolean;
  /** Informational entry: its key is not an AppSettings key. */
  panel?: boolean;
}

export interface SettingsSection {
  /** Translation key of the category: stable whatever the language, it identifies the section. */
  categoryKey: TranslationKey;
  /** Translated name of the category. */
  category: string;
  settings: SettingDefinition[];
}

/** Translator that also fills `{shortcut}` with the platform's send shortcut (descriptions such as enterToSend). */
export function withSendShortcut(t: Translator, platform: Platform): Translator {
  const shortcut = formatAccelerator('CommandOrControl+Return', platform);
  return (key, params) => t(key, { shortcut, ...params });
}

export function settingTitle(def: SettingDefinition, t: Translator): string {
  return t(def.titleKey, def.titleParams);
}

export function settingDescription(def: SettingDefinition, t: Translator): string {
  return t(def.descriptionKey);
}

/** Options of a choice setting, translated. */
export function settingOptions(def: SettingDefinition, t: Translator): { value: string; label: string }[] {
  return (def.options ?? []).map(option => ({ value: option.value, label: option.labelKey ? t(option.labelKey) : option.label ?? option.value }));
}

function themeOptionsOfKind(kind: ThemeKind): SettingOption[] {
  return THEMES.filter(theme => theme.kind === kind).map(theme => ({ value: theme.id, labelKey: theme.labelKey }));
}

/** Category of a rebindable shortcut, from the prefix of its id. */
function shortcutCategory(id: string): TranslationKey {
  if (id.startsWith('editor.')) {
    return 'settings.category.shortcutsEditor';
  }

  if (id.startsWith('tab.')) {
    return 'settings.category.shortcutsTabs';
  }

  const isView = ['layout.', 'theme.', 'formattingBar.', 'sidebar.'].some(prefix => id.startsWith(prefix));
  return isView ? 'settings.category.shortcutsView' : 'settings.category.shortcutsApp';
}

const APP_SHORTCUT_DEFINITIONS: SettingDefinition[] = APP_SHORTCUTS.map(shortcut => ({
  key: `shortcut:${shortcut.id}`,
  shortcutId: shortcut.id,
  categoryKey: shortcutCategory(shortcut.id),
  titleKey: shortcut.labelKey,
  titleParams: shortcut.labelParams,
  descriptionKey: 'settings.shortcut.description' as const,
  control: 'shortcut' as const,
}));

/** Single source of truth for the settings panel: adding a setting = adding an entry here (its category belongs to an area, see settings-areas.ts). */
export const SETTING_DEFINITIONS: SettingDefinition[] = [
  {
    key: 'language',
    categoryKey: 'settings.category.general',
    titleKey: 'settings.language.title',
    descriptionKey: 'settings.language.description',
    control: 'segmented',
    options: LANGUAGES.map(language => ({ value: language.id, label: language.label })),
  },
  {
    key: 'launchAtStartup',
    categoryKey: 'settings.category.general',
    titleKey: 'settings.launchAtStartup.title',
    descriptionKey: 'settings.launchAtStartup.description',
    control: 'checkbox',
  },
  {
    key: 'showMenuBarIcon',
    categoryKey: 'settings.category.general',
    titleKey: 'settings.showMenuBarIcon.title',
    descriptionKey: 'settings.showMenuBarIcon.description',
    control: 'checkbox',
    platforms: ['mac'],
  },
  {
    key: 'autoUpdate',
    categoryKey: 'settings.category.general',
    titleKey: 'settings.autoUpdate.title',
    descriptionKey: 'settings.autoUpdate.description',
    control: 'checkbox',
  },
  {
    key: 'updateCheck',
    categoryKey: 'settings.category.general',
    titleKey: 'settings.updateCheck.title',
    descriptionKey: 'settings.updateCheck.description',
    control: 'updateCheck',
    fixed: true,
    panel: true,
  },
  {
    key: 'remoteImages',
    categoryKey: 'settings.category.security',
    titleKey: 'settings.remoteImages.title',
    descriptionKey: 'settings.remoteImages.description',
    control: 'imagePolicy',
  },
  {
    key: 'remoteImagesAllowed',
    categoryKey: 'settings.category.security',
    titleKey: 'settings.remoteImagesAllowed.title',
    descriptionKey: 'settings.remoteImagesAllowed.description',
    control: 'imageSites',
    dependsOn: { key: 'remoteImages', value: 'allowList' },
    hiddenFromSearch: true,
  },
  {
    key: 'theme',
    categoryKey: 'settings.category.appearance',
    titleKey: 'settings.theme.title',
    descriptionKey: 'settings.theme.description',
    control: 'theme',
    options: [
      ...THEMES.map(theme => ({ value: theme.id, labelKey: theme.labelKey })),
      { value: 'system', labelKey: 'settings.theme.system' },
    ],
  },
  {
    key: 'preferredDarkTheme',
    categoryKey: 'settings.category.appearance',
    titleKey: 'settings.preferredDarkTheme.title',
    descriptionKey: 'settings.preferredDarkTheme.description',
    control: 'theme',
    dependsOn: { key: 'theme', value: 'system' },
    options: themeOptionsOfKind('dark'),
  },
  {
    key: 'preferredLightTheme',
    categoryKey: 'settings.category.appearance',
    titleKey: 'settings.preferredLightTheme.title',
    descriptionKey: 'settings.preferredLightTheme.description',
    control: 'theme',
    dependsOn: { key: 'theme', value: 'system' },
    options: themeOptionsOfKind('light'),
  },
  {
    key: 'showTags',
    categoryKey: 'settings.category.appearance',
    titleKey: 'settings.showTags.title',
    descriptionKey: 'settings.showTags.description',
    control: 'checkbox',
  },
  {
    key: 'zenAlwaysOnTop',
    categoryKey: 'settings.category.appearance',
    titleKey: 'settings.zenAlwaysOnTop.title',
    descriptionKey: 'settings.zenAlwaysOnTop.description',
    control: 'checkbox',
  },
  {
    key: 'showLineNumbers',
    categoryKey: 'settings.category.editor',
    titleKey: 'settings.showLineNumbers.title',
    descriptionKey: 'settings.showLineNumbers.description',
    control: 'checkbox',
  },
  {
    key: 'wordWrap',
    categoryKey: 'settings.category.editor',
    titleKey: 'settings.wordWrap.title',
    descriptionKey: 'settings.wordWrap.description',
    control: 'checkbox',
  },
  {
    key: 'trailingLine',
    categoryKey: 'settings.category.editor',
    titleKey: 'settings.trailingLine.title',
    descriptionKey: 'settings.trailingLine.description',
    control: 'checkbox',
  },
  {
    key: 'lineBreaks',
    categoryKey: 'settings.category.editor',
    titleKey: 'settings.lineBreaks.title',
    descriptionKey: 'settings.lineBreaks.description',
    control: 'segmented',
    options: [
      { value: 'markdown', labelKey: 'settings.option.lineBreaksMarkdown' },
      { value: 'text', labelKey: 'settings.option.lineBreaksText' },
    ],
  },
  {
    key: 'showOutline',
    categoryKey: 'settings.category.editor',
    titleKey: 'settings.showOutline.title',
    descriptionKey: 'settings.showOutline.description',
    control: 'checkbox',
  },
  {
    key: 'showBreadcrumbs',
    categoryKey: 'settings.category.editor',
    titleKey: 'settings.showBreadcrumbs.title',
    descriptionKey: 'settings.showBreadcrumbs.description',
    control: 'checkbox',
  },
  {
    key: 'hideScrollbar',
    categoryKey: 'settings.category.editor',
    titleKey: 'settings.hideScrollbar.title',
    descriptionKey: 'settings.hideScrollbar.description',
    control: 'checkbox',
  },
  {
    key: 'openInPreview',
    categoryKey: 'settings.category.editor',
    titleKey: 'settings.openInPreview.title',
    descriptionKey: 'settings.openInPreview.description',
    control: 'checkbox',
  },
  {
    key: 'temporaryTabs',
    categoryKey: 'settings.category.editor',
    titleKey: 'settings.temporaryTabs.title',
    descriptionKey: 'settings.temporaryTabs.description',
    control: 'checkbox',
  },
  {
    key: 'formattingBarEnabled',
    categoryKey: 'settings.category.formattingBar',
    titleKey: 'settings.formattingBarEnabled.title',
    descriptionKey: 'settings.formattingBarEnabled.description',
    control: 'checkbox',
  },
  {
    key: 'formattingBarMode',
    categoryKey: 'settings.category.formattingBar',
    titleKey: 'settings.formattingBarMode.title',
    descriptionKey: 'settings.formattingBarMode.description',
    control: 'segmented',
    dependsOn: { key: 'formattingBarEnabled', value: true },
    options: [
      { value: 'full', labelKey: 'settings.option.full' },
      { value: 'compact', labelKey: 'settings.option.compact' },
    ],
  },
  {
    key: 'formattingBarStyle',
    categoryKey: 'settings.category.formattingBar',
    titleKey: 'settings.formattingBarStyle.title',
    descriptionKey: 'settings.formattingBarStyle.description',
    control: 'segmented',
    dependsOn: { key: 'formattingBarEnabled', value: true },
    options: [
      { value: 'pinned', labelKey: 'settings.option.pinned' },
      { value: 'floating', labelKey: 'settings.option.floating' },
    ],
  },
  {
    key: 'formattingBarPosition',
    categoryKey: 'settings.category.formattingBar',
    titleKey: 'settings.formattingBarPosition.title',
    descriptionKey: 'settings.formattingBarPosition.description',
    control: 'segmented',
    dependsOn: { key: 'formattingBarEnabled', value: true },
    options: [
      { value: 'top', labelKey: 'settings.option.top' },
      { value: 'bottom', labelKey: 'settings.option.bottom' },
      { value: 'left', labelKey: 'settings.option.left' },
      { value: 'right', labelKey: 'settings.option.right' },
    ],
  },
  {
    key: 'collectionsExclude',
    categoryKey: 'settings.category.collections',
    titleKey: 'settings.collectionsExclude.title',
    descriptionKey: 'settings.collectionsExclude.description',
    control: 'list',
  },
  {
    key: 'globalShortcut',
    categoryKey: 'settings.category.globalShortcut',
    titleKey: 'settings.globalShortcut.title',
    descriptionKey: 'settings.globalShortcut.description',
    control: 'shortcut',
  },
  {
    key: 'shortcutMode',
    categoryKey: 'settings.category.globalShortcut',
    titleKey: 'settings.shortcutMode.title',
    descriptionKey: 'settings.shortcutMode.description',
    control: 'segmented',
    options: [
      { value: 'overlay', labelKey: 'settings.option.overlay' },
      { value: 'app', labelKey: 'settings.option.app' },
    ],
  },
  {
    key: 'overlayWidth',
    categoryKey: 'settings.category.overlay',
    titleKey: 'settings.overlayWidth.title',
    descriptionKey: 'settings.overlayWidth.description',
    control: 'slider',
    min: 200,
    max: 800,
    step: 10,
  },
  {
    key: 'overlayHeight',
    categoryKey: 'settings.category.overlay',
    titleKey: 'settings.overlayHeight.title',
    descriptionKey: 'settings.overlayHeight.description',
    control: 'slider',
    min: 200,
    max: 1200,
    step: 10,
  },
  {
    key: 'enterToSend',
    categoryKey: 'settings.category.overlay',
    titleKey: 'settings.enterToSend.title',
    descriptionKey: 'settings.enterToSend.description',
    control: 'checkbox',
  },
  {
    key: 'mcpEnabled',
    categoryKey: 'settings.category.mcp',
    titleKey: 'settings.mcpEnabled.title',
    descriptionKey: 'settings.mcpEnabled.description',
    control: 'checkbox',
  },
  {
    key: 'mcpPort',
    categoryKey: 'settings.category.mcp',
    titleKey: 'settings.mcpPort.title',
    descriptionKey: 'settings.mcpPort.description',
    control: 'number',
    dependsOn: { key: 'mcpEnabled', value: true },
    min: 1024,
    max: 65535,
    step: 1,
  },
  {
    key: 'mcpToken',
    categoryKey: 'settings.category.mcp',
    titleKey: 'settings.mcpToken.title',
    descriptionKey: 'settings.mcpToken.description',
    control: 'mcpToken',
    dependsOn: { key: 'mcpEnabled', value: true },
    fixed: true,
  },
  {
    key: 'mcpConnection',
    categoryKey: 'settings.category.mcp',
    titleKey: 'settings.mcpConnection.title',
    descriptionKey: 'settings.mcpConnection.description',
    control: 'mcpConnection',
    dependsOn: { key: 'mcpEnabled', value: true },
    fixed: true,
    panel: true,
  },
  {
    key: 'syncStatus',
    categoryKey: 'sync.settings.category',
    titleKey: 'sync.settings.status.title',
    descriptionKey: 'sync.settings.status.description',
    control: 'syncStatus',
    fixed: true,
    panel: true,
  },
  {
    key: 'syncDeviceName',
    categoryKey: 'sync.settings.category',
    titleKey: 'sync.settings.deviceName.title',
    descriptionKey: 'sync.settings.deviceName.description',
    control: 'syncDeviceName',
  },
  {
    key: 'syncPaused',
    categoryKey: 'sync.settings.category',
    titleKey: 'sync.settings.paused.title',
    descriptionKey: 'sync.settings.paused.description',
    control: 'checkbox',
  },
  {
    key: 'syncScreen',
    categoryKey: 'sync.settings.category',
    titleKey: 'sync.settings.screen.title',
    descriptionKey: 'sync.settings.screen.description',
    control: 'syncScreen',
    fixed: true,
    panel: true,
  },
  {
    key: 'receivedCollectionsFolder',
    categoryKey: 'sync.settings.category',
    titleKey: 'csync.settings.receivedFolder.title',
    descriptionKey: 'csync.settings.receivedFolder.description',
    control: 'receivedFolder',
  },
  {
    key: 'syncPort',
    categoryKey: 'sync.settings.category',
    titleKey: 'sync.settings.port.title',
    descriptionKey: 'sync.settings.port.description',
    control: 'number',
    min: 1024,
    max: 65535,
    step: 1,
  },
  ...APP_SHORTCUT_DEFINITIONS,
];

/** Definitions that apply to `platform` (those without `platforms` apply everywhere). */
export function definitionsForPlatform(definitions: SettingDefinition[], platform: Platform): SettingDefinition[] {
  return definitions.filter(def => !def.platforms || def.platforms.includes(platform));
}

/** Definitions worth showing with these settings: those depending on another setting need its value. */
export function definitionsInEffect(definitions: SettingDefinition[], settings: AppSettings): SettingDefinition[] {
  return definitions.filter(def => !def.dependsOn || settings[def.dependsOn.key] === def.dependsOn.value);
}

/** Definitions the search looks into: also those without effect for now, unless they ask to stay hidden. */
export function searchableDefinitions(definitions: SettingDefinition[], settings: AppSettings): SettingDefinition[] {
  const inEffect = new Set(definitionsInEffect(definitions, settings));
  return definitions.filter(def => !def.hiddenFromSearch || inEffect.has(def));
}

/** Lower case without accents: "theme" finds « Thème ». */
function normalize(text: string): string {
  return text.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase();
}

/** Match on the translated category, title, description or key, ignoring case and accents; every word of the query must match. */
export function filterSettings(definitions: SettingDefinition[], query: string, t: Translator): SettingDefinition[] {
  const words = normalize(query).split(/\s+/).filter(Boolean);

  if (words.length === 0) {
    return definitions;
  }

  return definitions.filter(def => {
    // Shortcut entries have synthetic keys (`shortcut:search.global`) that would only add false matches: their
    // group is searched with the name of the whole area instead
    const extra = def.shortcutId ? t('settings.area.shortcuts') : def.key;
    const haystack = normalize(`${t(def.categoryKey)} ${settingTitle(def, t)} ${settingDescription(def, t)} ${extra}`);
    return words.every(word => haystack.includes(word));
  });
}

/** Groups definitions by category, keeping the declaration order. */
export function groupByCategory(definitions: SettingDefinition[], t: Translator): SettingsSection[] {
  const sections = new Map<TranslationKey, SettingDefinition[]>();
  for (const def of definitions) {
    const list = sections.get(def.categoryKey) ?? [];
    list.push(def);
    sections.set(def.categoryKey, list);
  }
  return [...sections].map(([categoryKey, settings]) => ({ categoryKey, category: t(categoryKey), settings }));
}
