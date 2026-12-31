import { Translator } from '../../core/i18n/translate';
import { TranslationKey } from '../../core/i18n/translations';
import { SettingDefinition, SettingsSection, groupByCategory } from './settings-definitions';

export type SettingsAreaId = 'general' | 'appearance' | 'editor' | 'quickNote' | 'connections' | 'shortcuts';

/** One tab of the settings panel: a few related categories, shown together. */
export interface SettingsArea {
  id: SettingsAreaId;
  labelKey: TranslationKey;
  /** `d` of the stroked icon (24 × 24 viewBox). */
  icon: string;
  /** Categories of the area, in display order. */
  categories: TranslationKey[];
}

export const SETTINGS_AREAS: readonly SettingsArea[] = [
  {
    id: 'general',
    labelKey: 'settings.area.general',
    icon: 'M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6',
    categories: ['settings.category.general', 'settings.category.security'],
  },
  {
    id: 'appearance',
    labelKey: 'settings.area.appearance',
    icon: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18zM12 3v18M12 8h7M12 12h9M12 16h7',
    categories: ['settings.category.appearance'],
  },
  {
    id: 'editor',
    labelKey: 'settings.area.editor',
    icon: 'M12 20h9M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4z',
    categories: ['settings.category.editor', 'settings.category.formattingBar'],
  },
  {
    id: 'quickNote',
    labelKey: 'settings.area.quickNote',
    icon: 'M13 2L4 14h7l-1 8 9-12h-7z',
    categories: ['settings.category.globalShortcut', 'settings.category.overlay'],
  },
  {
    id: 'connections',
    labelKey: 'settings.area.connections',
    icon: 'M10 13a5 5 0 0 0 7.5.5l3-3a5 5 0 0 0-7-7l-1.7 1.7M14 11a5 5 0 0 0-7.5-.5l-3 3a5 5 0 0 0 7 7l1.7-1.7',
    categories: ['sync.settings.category', 'settings.category.collections', 'settings.category.mcp'],
  },
  {
    id: 'shortcuts',
    labelKey: 'settings.area.shortcuts',
    icon: 'M3 6h18a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1zM6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10',
    categories: [
      'settings.category.shortcutsApp', 'settings.category.shortcutsView', 'settings.category.shortcutsTabs', 'settings.category.shortcutsEditor',
    ],
  },
];

/** Area showing a category, if any. */
export function areaOfCategory(category: string): SettingsArea | null {
  return SETTINGS_AREAS.find(area => area.categories.some(key => key === category)) ?? null;
}

/** Sections of an area, in the order it declares its categories; the empty ones are left out. */
export function sectionsOfArea(area: SettingsArea, definitions: SettingDefinition[], t: Translator): SettingsSection[] {
  const sections = groupByCategory(definitions, t);
  return area.categories.flatMap(category => sections.filter(section => section.categoryKey === category));
}
