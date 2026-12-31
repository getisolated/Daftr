import { ChangeDetectionStrategy, Component, computed, inject, input, signal } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { APP_SHORTCUTS, defaultAcceleratorFor, findShortcutConflict, shortcutLabel } from '../../core/models/app-shortcuts.model';
import { AppSettings, DEFAULT_SETTINGS, SettingsPatch } from '../../core/models/settings.model';
import { PlatformService } from '../../core/services/platform.service';
import { SettingsService } from '../../core/services/settings.service';
import {
  acceleratorKeyLabels, formatAccelerator, isReservedAccelerator, keyEventToAccelerator, physicalKeyOf,
} from '../../core/utils/accelerator.util';
import { ChipListComponent } from '../../shared/ui/chip-list.component';
import { SegmentedComponent } from '../../shared/ui/segmented.component';
import { ToggleComponent } from '../../shared/ui/toggle.component';
import { CollectionFolderSettingComponent } from '../sync/collection-folder-setting.component';
import { SyncSettingsComponent } from '../sync/sync-settings.component';
import { ImagePolicySettingComponent } from './image-policy-setting.component';
import { McpSettingsComponent } from './mcp-settings.component';
import { SettingControl, SettingDefinition, settingDescription, settingOptions, settingTitle, withSendShortcut } from './settings-definitions';
import { ThemePickerComponent } from './theme-picker.component';
import { UpdateCheckComponent } from './update-check.component';

/** Small controls, at the end of the line of the title; the others take the whole width below it. */
const INLINE_CONTROLS: readonly SettingControl[] = ['checkbox', 'number', 'shortcut'];

/** One setting of the panel: its title, its description and the control that edits it, applied at once. */
@Component({
  selector: 'app-setting-row',
  standalone: true,
  imports: [
    ChipListComponent, CollectionFolderSettingComponent, ImagePolicySettingComponent, McpSettingsComponent, SegmentedComponent,
    SyncSettingsComponent, ThemePickerComponent, ToggleComponent, UpdateCheckComponent,
  ],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '[class.inline]': 'inline()' },
  templateUrl: './setting-row.component.html',
  styleUrls: ['./setting-row.component.scss'],
})
export class SettingRowComponent {
  protected readonly i18n = inject(I18nService);
  private readonly settingsService = inject(SettingsService);
  private readonly platform = inject(PlatformService).platform;

  public readonly def = input.required<SettingDefinition>();

  /** Waiting for a key combination (shortcuts). */
  protected readonly recording = signal(false);
  protected readonly shortcutError = signal<string | null>(null);
  /** Long descriptions are cut to two lines until they are clicked. */
  protected readonly expanded = signal(false);

  private readonly settings = this.settingsService.settings;
  private readonly describe = withSendShortcut(this.i18n.t, this.platform);

  protected readonly inline = computed(() => INLINE_CONTROLS.includes(this.def().control));
  protected readonly title = computed(() => settingTitle(this.def(), this.i18n.t));
  /** The in-app shortcuts all share the same one: the panel shows it once, above them. */
  protected readonly description = computed(() => (this.def().shortcutId ? '' : settingDescription(this.def(), this.describe)));
  protected readonly options = computed(() => settingOptions(this.def(), this.i18n.t));
  protected readonly value = computed<unknown>(() => this.settings()[this.def().key as keyof AppSettings]);
  protected readonly text = computed(() => String(this.value()));
  protected readonly list = computed<string[]>(() => {
    const value = this.value();
    return Array.isArray(value) ? value : [];
  });
  protected readonly systemThemes = computed(() => [this.settings().preferredLightTheme, this.settings().preferredDarkTheme]);
  protected readonly keys = computed(() => {
    const { shortcutId } = this.def();
    const accelerator = shortcutId ? this.settingsService.appShortcuts()[shortcutId] : this.settings().globalShortcut;
    return acceleratorKeyLabels(accelerator ?? '', this.platform);
  });

  protected readonly modified = computed(() => {
    const { fixed, shortcutId, key } = this.def();

    if (fixed) {
      return false;
    }

    if (shortcutId) {
      return shortcutId in this.settings().appShortcuts;
    }

    const value = this.value();
    const defaultValue = DEFAULT_SETTINGS[key as keyof AppSettings];

    // Lists are compared by content: a saved copy is never the same array as the default one
    if (Array.isArray(value) && Array.isArray(defaultValue)) {
      return value.join('\n') !== defaultValue.join('\n');
    }

    return value !== defaultValue;
  });

  protected readonly removeLabel = (name: string): string => this.i18n.t('settings.modal.removeItem', { name });

  protected async reset(): Promise<void> {
    const { shortcutId, key } = this.def();
    this.shortcutError.set(null);

    if (shortcutId) {
      await this.setAppShortcut(shortcutId, null);
      return;
    }

    await this.save(DEFAULT_SETTINGS[key as keyof AppSettings]);
  }

  protected async save(value: unknown): Promise<void> {
    // The main process validates every value (type, bounds) before applying it
    await this.settingsService.update({ [this.def().key]: value } as SettingsPatch);
  }

  protected async onNumberChange(event: Event): Promise<void> {
    const field = event.target as HTMLInputElement;
    const value = Number(field.value);

    if (field.value !== '' && Number.isFinite(value)) {
      await this.save(value);
    }

    // Re-sync with the value actually applied (the main process clamps to its bounds)
    field.value = this.text();
  }

  protected startRecording(event: Event): void {
    this.shortcutError.set(null);
    this.recording.set(true);

    // WebKit (macOS) does not focus a clicked button: without focus, keydown never reaches the recorder
    // and Escape closes the settings. Focusing after the mousedown cannot trigger the (blur) that cancels.
    if (event.currentTarget instanceof HTMLElement) {
      event.currentTarget.focus();
    }
  }

  protected async onShortcutKeydown(event: KeyboardEvent): Promise<void> {
    if (!this.recording()) {
      return;
    }

    event.preventDefault();
    event.stopPropagation();

    if (event.key === 'Escape') {
      this.recording.set(false);
      return;
    }

    // On macOS ⌘ is recorded as CommandOrControl (⌘ in the global shortcut too) and ⌃ as Control
    const accelerator = keyEventToAccelerator(event, { platform: this.platform });

    if (!accelerator) {
      return;
    }

    this.recording.set(false);
    const shortcut = formatAccelerator(accelerator, this.platform);

    // Kept by the system (⌘Q, ⌘H, ⌘M, ⌘Tab, ⌘Space… on macOS): the app would never receive it
    if (isReservedAccelerator(accelerator, this.platform)) {
      this.shortcutError.set(this.i18n.t('settings.modal.shortcutReserved', { shortcut }));
      return;
    }

    const { shortcutId } = this.def();

    if (shortcutId) {
      const conflict = findShortcutConflict(shortcutId, accelerator, this.settingsService.appShortcuts());

      if (conflict) {
        const label = shortcutLabel(conflict, this.i18n.t);
        this.shortcutError.set(this.i18n.t('settings.modal.shortcutConflict', { shortcut, label }));
        return;
      }

      await this.setAppShortcut(shortcutId, accelerator);
      return;
    }

    // The physical key lets macOS register the key that carries this letter in the current layout
    const result = await this.settingsService.update({ globalShortcut: accelerator, globalShortcutPhysicalKey: physicalKeyOf(event) });

    if (result && !result.ok) {
      this.shortcutError.set(this.i18n.t('settings.modal.shortcutUnavailable', { shortcut }));
    }
  }

  /** Stores an override, or drops it (null / same as the default) so the default keeps applying. */
  private async setAppShortcut(id: string, accelerator: string | null): Promise<void> {
    const overrides = { ...this.settings().appShortcuts };
    const definition = APP_SHORTCUTS.find(shortcut => shortcut.id === id);
    const defaultAccelerator = definition ? defaultAcceleratorFor(definition, this.platform) : undefined;

    if (accelerator === null || accelerator === defaultAccelerator) {
      delete overrides[id];
    }
    else {
      overrides[id] = accelerator;
    }

    await this.settingsService.update({ appShortcuts: overrides });
  }
}
