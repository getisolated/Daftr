import { ChangeDetectionStrategy, Component, computed, inject } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { UpdateService } from '../../core/services/update.service';

/** "Check for updates" of the settings: the button, then what it found. */
@Component({
  selector: 'app-update-check',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div class="row">
      <button class="btn" type="button" [disabled]="checking() || updates.applying()" (click)="updates.check()">
        {{ i18n.t(checking() ? 'settings.updateCheck.checking' : 'settings.updateCheck.check') }}
      </button>
      @if (available()) {
        <button class="btn primary" type="button" [disabled]="updates.applying()" (click)="updates.openDialog()">{{ i18n.t('settings.updateCheck.install') }}</button>
      }
      <span class="status" role="status">{{ message() }}</span>
    </div>
  `,
  styleUrls: ['../sync/sync-panel.scss'],
})
export class UpdateCheckComponent {
  protected readonly i18n = inject(I18nService);
  protected readonly updates = inject(UpdateService);

  protected readonly checking = computed(() => this.updates.checkState() === 'checking');
  protected readonly available = computed(() => (this.checking() ? null : this.updates.info()));
  protected readonly message = computed(() => {
    const info = this.available();

    if (this.updates.checkState() === 'failed') {
      return this.i18n.t('settings.updateCheck.failed');
    }

    if (info) {
      return this.i18n.t('settings.updateCheck.available', { version: info.version });
    }

    return this.updates.checkState() === 'upToDate' ? this.i18n.t('settings.updateCheck.upToDate') : '';
  });
}
