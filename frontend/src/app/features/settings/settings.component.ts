import { ChangeDetectionStrategy, Component, ElementRef, computed, effect, inject, signal, viewChild } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { appVersion } from '../../core/services/desktop-api';
import { PlatformService } from '../../core/services/platform.service';
import { SettingsService } from '../../core/services/settings.service';
import { DaftrLogotypeComponent } from '../../shared/ui/brand.component';
import { SettingRowComponent } from './setting-row.component';
import { SETTINGS_AREAS, SettingsAreaId, areaOfCategory, sectionsOfArea } from './settings-areas';
import {
  SETTING_DEFINITIONS, definitionsForPlatform, definitionsInEffect, filterSettings, searchableDefinitions, withSendShortcut,
} from './settings-definitions';

/**
 * Settings, in a panel beside the page: the notes stay visible and usable, so every change is judged on the spot.
 * One area at a time, or the results of the search across all of them.
 */
@Component({
  selector: 'app-settings',
  standalone: true,
  imports: [DaftrLogotypeComponent, SettingRowComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './settings.component.html',
  styleUrls: ['./settings.component.scss'],
})
export class SettingsComponent {
  protected readonly i18n = inject(I18nService);
  private readonly settingsService = inject(SettingsService);
  private readonly platform = inject(PlatformService).platform;
  /** Settings that apply to this platform: the only ones shown, searched and counted. */
  private readonly definitions = definitionsForPlatform(SETTING_DEFINITIONS, this.platform);
  private readonly searchTranslator = withSendShortcut(this.i18n.t, this.platform);

  private readonly searchRef = viewChild<ElementRef<HTMLInputElement>>('search');
  private readonly contentRef = viewChild<ElementRef<HTMLElement>>('content');
  /** What had the focus before the panel opened: it gets it back. */
  private previousFocus: Element | null = null;

  protected readonly areas = SETTINGS_AREAS;
  protected readonly isOpen = this.settingsService.isOpen;
  protected readonly query = signal('');
  protected readonly searching = computed(() => this.query().trim() !== '');
  /** Kept from one opening to the next. */
  protected readonly areaId = signal<SettingsAreaId>('general');
  /** Version shown under the logotype; null until known, or outside the desktop app. */
  protected readonly version = signal<string | null>(null);

  /** The search also finds the settings hidden because the one they depend on is off. */
  private readonly found = computed(() => {
    const definitions = searchableDefinitions(this.definitions, this.settingsService.settings());
    return filterSettings(definitions, this.query(), this.searchTranslator);
  });
  /** What the panel lists: the current area, or every area with a result. */
  protected readonly groups = computed(() => {
    const searching = this.searching();
    const areas = searching ? this.areas : this.areas.filter(area => area.id === this.areaId());
    const definitions = searching ? this.found() : definitionsInEffect(this.definitions, this.settingsService.settings());

    return areas
      .map(area => ({ area, sections: sectionsOfArea(area, definitions, this.i18n.t) }))
      .filter(group => group.sections.length > 0);
  });
  protected readonly countLabel = computed(() => this.i18n.plural('settings.modal.count', this.found().length));

  constructor() {
    void appVersion().then(version => this.version.set(version));

    effect(() => {
      if (this.isOpen()) {
        this.onOpened(this.settingsService.openedCategory());
      }
      else {
        this.onClosed();
      }
    });
  }

  protected close(): void {
    this.settingsService.close();
  }

  protected showArea(id: SettingsAreaId): void {
    this.query.set('');
    this.areaId.set(id);
    this.contentRef()?.nativeElement.scrollTo({ top: 0 });
  }

  protected clearSearch(): void {
    this.query.set('');
    this.searchRef()?.nativeElement.focus();
  }

  private onOpened(category: string | null): void {
    const area = category === null ? null : areaOfCategory(category);
    this.previousFocus = document.activeElement;
    this.query.set('');

    if (area) {
      this.areaId.set(area.id);
    }

    // Once the panel is rendered
    setTimeout(() => {
      this.searchRef()?.nativeElement.focus();

      if (category !== null) {
        const section = this.contentRef()?.nativeElement.querySelector(`[data-category="${CSS.escape(category)}"]`);
        section?.scrollIntoView({ block: 'start' });
      }
    });
  }

  private onClosed(): void {
    const target = this.previousFocus;
    this.previousFocus = null;

    // Once the panel is gone; the focus is left alone when it already moved somewhere else
    setTimeout(() => {
      if (target instanceof HTMLElement && target.isConnected && document.activeElement === document.body) {
        target.focus();
      }
    });
  }
}
