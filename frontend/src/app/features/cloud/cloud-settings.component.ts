import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { CloudService } from '../../core/services/cloud.service';
import { ConfirmDialogAction, ConfirmDialogComponent } from '../../shared/ui/confirm-dialog.component';
import { CloudConnectComponent } from './cloud-connect.component';
import { CloudDevicesComponent } from './cloud-devices.component';

/** Settings → Cloud: how to get a cloud, or its state, its devices, its recovery key and how to turn it off. */
@Component({
  selector: 'app-cloud-settings',
  standalone: true,
  imports: [CloudConnectComponent, CloudDevicesComponent, ConfirmDialogComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (overview(); as state) {
      @if (state.server === null) {
        <app-cloud-connect />
      } @else {
        @if (indicator(); as shown) {
          <div class="status">
            <span class="dot" [class]="shown.tone"></span>
            <span>{{ shown.label }}</span>
          </div>
          @if (shown.detail; as detail) {
            <div [class]="shown.tone === 'error' ? 'error' : 'hint'">{{ detail }}</div>
          }
        }
        <div class="hint">{{ i18n.t('cloud.settings.server', { server: state.server }) }}</div>
        @for (request of state.requests; track request.deviceKey) {
          <div class="device">
            <span class="text">{{ i18n.t('cloud.request.title', { name: request.deviceName }) }}</span>
            <button class="btn" type="button" (click)="cloud.resumeRequest(request.deviceKey)">{{ i18n.t('cloud.request.answer') }}</button>
          </div>
        }
        <div class="row actions">
          <button class="btn" type="button" [disabled]="busy() || paused()" (click)="syncNow()">{{ i18n.t('cloud.settings.syncNow') }}</button>
          <button class="btn" type="button" (click)="cloud.openDialog('link')">{{ i18n.t('cloud.settings.linkDevice') }}</button>
          <button class="btn" type="button" (click)="cloud.openDialog('recovery')">{{ i18n.t('cloud.settings.recoveryKey') }}</button>
          <button class="btn danger" type="button" [disabled]="busy()" (click)="confirming.set('disconnect')">{{ i18n.t('cloud.settings.disconnect') }}</button>
        </div>
        <app-cloud-devices />
      }
    }
    @if (error(); as message) {
      <div class="error" role="alert">{{ message }}</div>
    }
    @if (confirming() === 'disconnect') {
      <app-confirm-dialog
        [title]="i18n.t('cloud.disconnect.title')"
        [message]="i18n.t('cloud.disconnect.message')"
        [actions]="disconnectActions()"
        (chosen)="onDisconnectChosen($event)"
      />
    } @else if (confirming() === 'erase') {
      <app-confirm-dialog
        [title]="i18n.t('cloud.erase.title')"
        [message]="i18n.t('cloud.erase.message')"
        [actions]="eraseActions()"
        (chosen)="onEraseChosen($event)"
      />
    }
  `,
  styleUrls: ['../sync/sync-panel.scss', './cloud-settings.scss'],
})
export class CloudSettingsComponent {
  protected readonly i18n = inject(I18nService);
  protected readonly cloud = inject(CloudService);

  protected readonly overview = this.cloud.overview;
  protected readonly indicator = this.cloud.indicator;
  protected readonly paused = computed(() => this.overview()?.status?.state === 'paused');
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  /** Erasing the server is confirmed a second time: it concerns every device. */
  protected readonly confirming = signal<'disconnect' | 'erase' | null>(null);
  protected readonly disconnectActions = computed<ConfirmDialogAction[]>(() => [
    { id: 'keep', label: this.i18n.t('cloud.disconnect.keep') },
    { id: 'erase', label: this.i18n.t('cloud.disconnect.erase'), danger: true },
  ]);
  protected readonly eraseActions = computed<ConfirmDialogAction[]>(() => [
    { id: 'erase', label: this.i18n.t('cloud.erase.confirm'), danger: true },
  ]);

  protected async syncNow(): Promise<void> {
    await this.run(() => this.cloud.syncNow());
  }

  protected async onDisconnectChosen(choice: string | null): Promise<void> {
    this.confirming.set(choice === 'erase' ? 'erase' : null);

    if (choice === 'keep') {
      await this.run(() => this.cloud.disconnect(false));
    }
  }

  protected async onEraseChosen(choice: string | null): Promise<void> {
    this.confirming.set(null);

    if (choice === 'erase') {
      await this.run(() => this.cloud.disconnect(true));
    }
  }

  private async run(action: () => Promise<void>): Promise<void> {
    this.busy.set(true);
    this.error.set(null);

    try {
      await action();
    } catch (error) {
      this.error.set(this.cloud.errorMessage(error));
    } finally {
      this.busy.set(false);
    }
  }
}
