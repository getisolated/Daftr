import { ChangeDetectionStrategy, Component, computed, inject } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { CLOUD_SETTINGS_CATEGORY, CloudService } from '../../core/services/cloud.service';
import { SettingsService } from '../../core/services/settings.service';

/** Error of the cloud in the sidebar footer, like the one of the local sync: nothing is shown otherwise. */
@Component({
  selector: 'app-cloud-indicator',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (shown(); as indicator) {
      <button type="button" class="indicator" [title]="tooltip()" (click)="open()">
        <svg class="icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M17.5 19a4.5 4.5 0 0 0 .5-8.97A6 6 0 0 0 6.3 11.1 4 4 0 0 0 7 19z" />
        </svg>
        <span class="label">{{ indicator.label }}</span>
      </button>
    }
  `,
  styles: [`
    :host { display: block; }
    .indicator {
      display: flex;
      align-items: center;
      gap: 8px;
      width: 100%;
      height: 24px;
      padding: 0 10px;
      border: none;
      border-radius: 4px;
      background: transparent;
      color: var(--daftr-danger);
      font-family: inherit;
      font-size: 11.5px;
      cursor: pointer;
    }
    .indicator:hover { background: rgba(var(--daftr-hover-rgb), 0.08); }
    .label { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
    .icon { flex: none; }
  `],
})
export class CloudIndicatorComponent {
  private readonly i18n = inject(I18nService);
  private readonly cloud = inject(CloudService);
  private readonly settings = inject(SettingsService);

  protected readonly shown = computed(() => {
    const indicator = this.cloud.indicator();
    return indicator?.tone === 'error' ? indicator : null;
  });

  protected readonly tooltip = computed(() =>
    [this.shown()?.detail, this.i18n.t('cloud.status.open')].filter(Boolean).join('\n'));

  protected open(): void {
    this.settings.openAt(CLOUD_SETTINGS_CATEGORY);
  }
}
