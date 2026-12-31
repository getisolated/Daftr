import { TEXT_SIZE_MAX_PERCENT, TEXT_SIZE_MIN_PERCENT, TEXT_SIZE_STEP_PERCENT } from '../../core/utils/mobile.util';
import type { AppCapabilitiesDto } from '../../core/bindings/AppCapabilitiesDto';
import { LANGUAGES } from '../../core/i18n/language.model';
import { TranslationParams, Translator } from '../../core/i18n/translate';
import { TranslationKey } from '../../core/i18n/translations';
import { APP_SHORTCUTS } from '../../core/models/app-shortcuts.model';
import { THEMES, ThemeKind } from '../../core/models/theme.model';
import type { Platform } from '../../core/services/platform.service';
import { ZOOM_MAX_PERCENT, ZOOM_MIN_PERCENT, ZOOM_STEP_PERCENT } from '../../core/utils/zoom.util';

export type SettingControl =
  | 'checkbox' | 'number' | 'stepper' | 'select' | 'shortcut' | 'list' | 'mcpToken' | 'mcpConnection'
  | 'syncStatus' | 'syncDeviceName' | 'syncScreen' | 'receivedFolder';

/** Option of a select setting: a translated `labelKey`, or a literal `label` that is never translated (a language named in itself). */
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
  /** What the platform must be able to do for the setting to make sense. */
  requires?: keyof AppCapabilitiesDto;
  /** Only for a phone or a tablet. */
  mobileOnly?: boolean;
  /** No effect with the layout of a phone. */
  wideOnly?: boolean;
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

export function settingTitle(def: SettingDefinition, t: Translator): string {
  return t(def.titleKey, def.titleParams);
}

export function settingDescription(def: SettingDefinition, t: Translator): string {
  return t(def.descriptionKey);
}

/** Options of a select setting, translated. */
export function settingOptions(def: SettingDefinition, t: Translator): { value: string; label: string }[] {
  return (def.options ?? []).map(option => ({ value: option.value, label: option.labelKey ? t(option.labelKey) : option.label ?? option.value }));
}

function themeOptionsOfKind(kind: ThemeKind): SettingOption[] {
  return THEMES.filter(theme => theme.kind === kind).map(theme => ({ value: theme.id, labelKey: theme.labelKey }));
}

/** Single source of truth for the settings editor: adding a setting = adding an entry here. */
const APP_SHORTCUT_DEFINITIONS: SettingDefinition[] = APP_SHORTCUTS.map(shortcut => ({
  key: `shortcut:${shortcut.id}`,
  shortcutId: shortcut.id,
  categoryKey: 'settings.category.shortcuts' as const,
  titleKey: shortcut.labelKey,
  titleParams: shortcut.labelParams,
  descriptionKey: 'settings.shortcut.description' as const,
  control: 'shortcut' as const,
  requires: 'windowControls' as const,
}));

export const SETTING_DEFINITIONS: SettingDefinition[] = [
  {
    key: 'language',
    categoryKey: 'settings.category.general',
    titleKey: 'settings.language.title',
    descriptionKey: 'settings.language.description',
    control: 'select',
    options: LANGUAGES.map(language => ({ value: language.id, label: language.label })),
  },
  {
    key: 'launchAtStartup',
    requires: 'launchAtStartup',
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
    requires: 'updates',
    categoryKey: 'settings.category.general',
    titleKey: 'settings.autoUpdate.title',
    descriptionKey: 'settings.autoUpdate.description',
    control: 'checkbox',
  },
  {
    key: 'textSizePercent',
    mobileOnly: true,
    categoryKey: 'settings.category.appearance',
    titleKey: 'settings.textSizePercent.title',
    descriptionKey: 'settings.textSizePercent.description',
    control: 'stepper',
    min: TEXT_SIZE_MIN_PERCENT,
    max: TEXT_SIZE_MAX_PERCENT,
    step: TEXT_SIZE_STEP_PERCENT,
  },
  {
    key: 'theme',
    categoryKey: 'settings.category.appearance',
    titleKey: 'settings.theme.title',
    descriptionKey: 'settings.theme.description',
    control: 'select',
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
    control: 'select',
    options: themeOptionsOfKind('dark'),
  },
  {
    key: 'preferredLightTheme',
    categoryKey: 'settings.category.appearance',
    titleKey: 'settings.preferredLightTheme.title',
    descriptionKey: 'settings.preferredLightTheme.description',
    control: 'select',
    options: themeOptionsOfKind('light'),
  },
  {
    key: 'zoomPercent',
    // A phone changes the size of its texts instead (`textSizePercent`): the zoom of the window does nothing there
    requires: 'windowControls',
    categoryKey: 'settings.category.appearance',
    titleKey: 'settings.zoomPercent.title',
    descriptionKey: 'settings.zoomPercent.description',
    control: 'number',
    min: ZOOM_MIN_PERCENT,
    max: ZOOM_MAX_PERCENT,
    step: ZOOM_STEP_PERCENT,
  },
  {
    key: 'zenAlwaysOnTop',
    requires: 'windowControls',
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
    control: 'select',
    options: [
      { value: 'markdown', labelKey: 'settings.option.lineBreaksMarkdown' },
      { value: 'text', labelKey: 'settings.option.lineBreaksText' },
    ],
  },
  {
    key: 'showOutline',
    wideOnly: true,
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
    wideOnly: true,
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
    wideOnly: true,
    categoryKey: 'settings.category.formattingBar',
    titleKey: 'settings.formattingBarMode.title',
    descriptionKey: 'settings.formattingBarMode.description',
    control: 'select',
    options: [
      { value: 'full', labelKey: 'settings.option.full' },
      { value: 'compact', labelKey: 'settings.option.compact' },
    ],
  },
  {
    key: 'formattingBarStyle',
    wideOnly: true,
    categoryKey: 'settings.category.formattingBar',
    titleKey: 'settings.formattingBarStyle.title',
    descriptionKey: 'settings.formattingBarStyle.description',
    control: 'select',
    options: [
      { value: 'pinned', labelKey: 'settings.option.pinned' },
      { value: 'floating', labelKey: 'settings.option.floating' },
    ],
  },
  {
    key: 'formattingBarPosition',
    wideOnly: true,
    categoryKey: 'settings.category.formattingBar',
    titleKey: 'settings.formattingBarPosition.title',
    descriptionKey: 'settings.formattingBarPosition.description',
    control: 'select',
    options: [
      { value: 'top', labelKey: 'settings.option.top' },
      { value: 'bottom', labelKey: 'settings.option.bottom' },
      { value: 'left', labelKey: 'settings.option.left' },
      { value: 'right', labelKey: 'settings.option.right' },
    ],
  },
  {
    key: 'collectionsExclude',
    requires: 'collections',
    categoryKey: 'settings.category.collections',
    titleKey: 'settings.collectionsExclude.title',
    descriptionKey: 'settings.collectionsExclude.description',
    control: 'list',
  },
  {
    key: 'globalShortcut',
    requires: 'quickNote',
    categoryKey: 'settings.category.globalShortcut',
    titleKey: 'settings.globalShortcut.title',
    descriptionKey: 'settings.globalShortcut.description',
    control: 'shortcut',
  },
  {
    key: 'shortcutMode',
    requires: 'quickNote',
    categoryKey: 'settings.category.globalShortcut',
    titleKey: 'settings.shortcutMode.title',
    descriptionKey: 'settings.shortcutMode.description',
    control: 'select',
    options: [
      { value: 'overlay', labelKey: 'settings.option.overlay' },
      { value: 'app', labelKey: 'settings.option.app' },
    ],
  },
  {
    key: 'overlayWidth',
    requires: 'quickNote',
    categoryKey: 'settings.category.overlay',
    titleKey: 'settings.overlayWidth.title',
    descriptionKey: 'settings.overlayWidth.description',
    control: 'number',
    min: 200,
    max: 800,
    step: 10,
  },
  {
    key: 'overlayHeight',
    requires: 'quickNote',
    categoryKey: 'settings.category.overlay',
    titleKey: 'settings.overlayHeight.title',
    descriptionKey: 'settings.overlayHeight.description',
    control: 'number',
    min: 200,
    max: 1200,
    step: 10,
  },
  {
    key: 'enterToSend',
    requires: 'quickNote',
    categoryKey: 'settings.category.overlay',
    titleKey: 'settings.enterToSend.title',
    descriptionKey: 'settings.enterToSend.description',
    control: 'checkbox',
  },
  {
    key: 'mcpEnabled',
    requires: 'mcp',
    categoryKey: 'settings.category.mcp',
    titleKey: 'settings.mcpEnabled.title',
    descriptionKey: 'settings.mcpEnabled.description',
    control: 'checkbox',
  },
  {
    key: 'mcpPort',
    requires: 'mcp',
    categoryKey: 'settings.category.mcp',
    titleKey: 'settings.mcpPort.title',
    descriptionKey: 'settings.mcpPort.description',
    control: 'number',
    min: 1024,
    max: 65535,
    step: 1,
  },
  {
    key: 'mcpToken',
    requires: 'mcp',
    categoryKey: 'settings.category.mcp',
    titleKey: 'settings.mcpToken.title',
    descriptionKey: 'settings.mcpToken.description',
    control: 'mcpToken',
    fixed: true,
  },
  {
    key: 'mcpConnection',
    requires: 'mcp',
    categoryKey: 'settings.category.mcp',
    titleKey: 'settings.mcpConnection.title',
    descriptionKey: 'settings.mcpConnection.description',
    control: 'mcpConnection',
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
    requires: 'collections',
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

/** What the layout of the device tells: a phone or a tablet, and one page at a time. */
export interface DeviceLayout {
  mobile: boolean;
  compact: boolean;
}

/** Definitions of what this device can do and that act on its layout. */
export function definitionsForDevice(definitions: SettingDefinition[], can: AppCapabilitiesDto, { mobile, compact }: DeviceLayout): SettingDefinition[] {
  return definitions.filter(def => (!def.requires || can[def.requires]) && !(compact && def.wideOnly) && !(def.mobileOnly && !mobile));
}

/** Case-insensitive match on the translated category, title, description or key; every word of the query must match. */
export function filterSettings(definitions: SettingDefinition[], query: string, t: Translator): SettingDefinition[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return definitions;
  return definitions.filter(def => {
    // Shortcut entries have synthetic keys (`shortcut:search.global`) that would only add false matches
    const key = def.shortcutId ? '' : def.key;
    const haystack = `${t(def.categoryKey)} ${settingTitle(def, t)} ${settingDescription(def, t)} ${key}`.toLowerCase();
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
