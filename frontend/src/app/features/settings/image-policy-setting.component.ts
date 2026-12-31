import { ChangeDetectionStrategy, Component, computed, inject, input, signal } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { RemoteImages } from '../../core/models/settings.model';
import { ImagePolicyService } from '../../core/services/image-policy.service';
import { SettingsService } from '../../core/services/settings.service';
import { ChipListComponent } from '../../shared/ui/chip-list.component';
import { SegmentedComponent } from '../../shared/ui/segmented.component';

/** "Internet images" of the settings: the choice, with the reload a looser one needs, and the sites of the allow list. */
@Component({
  selector: 'app-image-policy-setting',
  standalone: true,
  imports: [ChipListComponent, SegmentedComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (part() === 'choice') {
      <app-segmented [label]="i18n.t('settings.remoteImages.title')" [value]="settings().remoteImages" [options]="options()" (valueChange)="choose($event)" />
      @if (policy.needsReload()) {
        <div class="row reload" role="status">
          <span class="status">{{ i18n.t('settings.remoteImages.reloadNeeded') }}</span>
          <button class="btn primary" type="button" (click)="policy.reload()">{{ i18n.t('settings.remoteImages.reload') }}</button>
        </div>
      }
    } @else {
      <app-chip-list
        [items]="settings().remoteImagesAllowed"
        [addLabel]="i18n.t('settings.remoteImagesAllowed.add')"
        [removeLabel]="removeLabel"
        (itemsChange)="allow($event)"
      />
      @if (refused(); as sites) {
        <div class="error" role="alert">{{ i18n.t('settings.remoteImagesAllowed.refused', { sites }) }}</div>
      }
    }
  `,
  styleUrls: ['../sync/sync-panel.scss'],
  styles: [`
    .reload { flex-wrap: nowrap; justify-content: space-between; margin-top: 10px; font-size: 12px; }
  `],
})
export class ImagePolicySettingComponent {
  protected readonly i18n = inject(I18nService);
  protected readonly policy = inject(ImagePolicyService);
  private readonly settingsService = inject(SettingsService);

  public readonly part = input.required<'choice' | 'sites'>();

  protected readonly settings = this.settingsService.settings;
  /** What was typed and is not a site, `null` when everything was kept. */
  protected readonly refused = signal<string | null>(null);
  protected readonly options = computed<{ value: RemoteImages; label: string }[]>(() => [
    { value: 'all', label: this.i18n.t('settings.option.imagesAll') },
    { value: 'none', label: this.i18n.t('settings.option.imagesNone') },
    { value: 'allowList', label: this.i18n.t('settings.option.imagesAllowList') },
  ]);

  protected readonly removeLabel = (name: string): string => this.i18n.t('settings.modal.removeItem', { name });

  protected async choose(value: string): Promise<void> {
    await this.settingsService.update({ remoteImages: value as RemoteImages });
  }

  protected async allow(sites: string[]): Promise<void> {
    const result = await this.settingsService.update({ remoteImagesAllowed: sites });
    // The main process reduces an address to its site, and drops what is not one
    const kept = result?.settings.remoteImagesAllowed ?? sites;
    const refused = sites.filter(site => !kept.some(host => site.toLowerCase().includes(host)));
    this.refused.set(refused.join(', ') || null);
  }
}
