import { ChangeDetectionStrategy, Component, OnInit, computed, effect, inject, signal, untracked } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { CloudDevice } from '../../core/models/cloud.model';
import { CloudService } from '../../core/services/cloud.service';
import { ConfirmDialogAction, ConfirmDialogComponent } from '../../shared/ui/confirm-dialog.component';

/** The devices that have access to the server, read from it; any of them but this one can be revoked. */
@Component({
  selector: 'app-cloud-devices',
  standalone: true,
  imports: [ConfirmDialogComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (devices().length > 0) {
      <h4 class="subtitle">{{ i18n.t('cloud.devices.title') }}</h4>
    }
    @for (device of devices(); track device.id) {
      <div class="device">
        <div class="text">
          <span class="name">{{ nameOf(device) }}</span>
          @if (device.current) {
            <span class="meta">({{ i18n.t('cloud.devices.current') }})</span>
          }
          <div class="meta">{{ i18n.t('cloud.devices.added', { date: dateOf(device) }) }}</div>
        </div>
        @if (!device.current) {
          <button class="btn danger" type="button" [disabled]="busy()" (click)="revoking.set(device)">{{ i18n.t('cloud.devices.revoke') }}</button>
        }
      </div>
    }
    @if (error(); as message) {
      <div class="error" role="alert">{{ message }}</div>
    }
    @if (revoking(); as device) {
      <app-confirm-dialog
        [title]="i18n.t('cloud.devices.revoke.title', { name: nameOf(device) })"
        [message]="i18n.t('cloud.devices.revoke.message')"
        [actions]="revokeActions()"
        (chosen)="onRevokeChosen(device, $event)"
      />
    }
  `,
  styleUrls: ['../sync/sync-panel.scss', './cloud-settings.scss'],
})
export class CloudDevicesComponent implements OnInit {
  protected readonly i18n = inject(I18nService);
  private readonly cloud = inject(CloudService);

  protected readonly devices = signal<CloudDevice[]>([]);
  protected readonly revoking = signal<CloudDevice | null>(null);
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly revokeActions = computed<ConfirmDialogAction[]>(() => [
    { id: 'revoke', label: this.i18n.t('cloud.devices.revoke'), danger: true },
  ]);

  constructor() {
    // A device was just linked: it is in the list from now on
    effect(() => {
      if (this.cloud.link()?.step === 'linked') {
        untracked(() => void this.load());
      }
    });
  }

  ngOnInit(): void {
    void this.load();
  }

  protected nameOf(device: CloudDevice): string {
    return device.name ?? this.i18n.t('cloud.devices.unnamed');
  }

  protected dateOf(device: CloudDevice): string {
    return new Date(device.createdAt).toLocaleDateString(this.i18n.language());
  }

  protected async onRevokeChosen(device: CloudDevice, choice: string | null): Promise<void> {
    this.revoking.set(null);

    if (choice !== 'revoke') {
      return;
    }

    this.busy.set(true);

    try {
      await this.cloud.revokeDevice(device.id);
      await this.load();
    } catch (error) {
      this.error.set(this.cloud.errorMessage(error));
    } finally {
      this.busy.set(false);
    }
  }

  private async load(): Promise<void> {
    this.error.set(null);

    try {
      this.devices.set(await this.cloud.devices());
    } catch (error) {
      this.error.set(this.cloud.errorMessage(error));
    }
  }
}
