import { ChangeDetectionStrategy, Component, ElementRef, OnDestroy, computed, effect, inject, signal, untracked } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { TranslationKey } from '../../core/i18n/translations';
import { CompactLayoutService } from '../../core/services/compact-layout.service';
import { SyncService } from '../../core/services/sync.service';
import { SyncDevicesComponent } from './sync-devices.component';
import { SyncPairingPanelComponent } from './sync-pairing-panel.component';
import { SyncScanComponent } from './sync-scan.component';
import { SyncShareComponent } from './sync-share.component';

/**
 * The "Synchronization" screen, a wide dialog: on the left what is shared (profile and collections against each trusted
 * device) then the devices, on the right "Link a device". It opens from the profile menu, the "to set up" row of the collections and
 * the settings; opening it starts the pairing mode and closing it stops it.
 */
@Component({
  selector: 'app-sync-screen',
  standalone: true,
  imports: [SyncShareComponent, SyncDevicesComponent, SyncPairingPanelComponent, SyncScanComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    '(document:keydown.escape)': 'onEscape()',
  },
  template: `
    <div class="backdrop" (click)="close()"></div>
    <div class="dialog" role="dialog" aria-modal="true" [attr.aria-label]="i18n.t('sync.screen.title')">
      <header class="header">
        @if (compact()) {
          <button class="back-btn" type="button" [attr.aria-label]="i18n.t('workspace.mobile.back')" (click)="back()">
            <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 18 9 12 15 6"/></svg>
          </button>
        }
        <h2 class="title">{{ i18n.t(titleKey()) }}</h2>
        @if (!scanning() && indicator(); as shown) {
          <span class="status" [title]="shown.reason ?? ''">
            <span class="dot" [class]="shown.tone"></span>
            {{ shown.label }}
          </span>
        }
        @if (!compact()) {
          <button class="close" type="button" [attr.aria-label]="i18n.t('sync.screen.close')" [title]="i18n.t('sync.screen.close')" (click)="close()">✕</button>
        }
      </header>
      @if (scanning()) {
        <app-sync-scan (linked)="layout.setPairing(null)" (enterCode)="layout.setPairing('join')" />
      } @else {
      <div class="columns">
        @if (!pairingPage()) {
        <div class="left" [class.returned]="returned()">
          <app-sync-share />
          <section class="devices">
            <h3 class="section">{{ i18n.t('sync.screen.devices') }}</h3>
            <app-sync-devices />
          </section>
          @if (compact()) {
            <button class="btn link-device" type="button" (click)="openPairing()">{{ i18n.t('sync.screen.pair') }}</button>
          }
        </div>
        }
        @if (!compact() || pairingPage()) {
          <aside class="right">
            <app-sync-pairing-panel />
          </aside>
        }
      </div>
      }
    </div>
  `,
  styleUrls: ['../profiles/profile-dialog.scss', './sync-screen-ui.scss', './sync-screen.component.scss'],
})
export class SyncScreenComponent implements OnDestroy {
  protected readonly i18n = inject(I18nService);
  private readonly sync = inject(SyncService);
  protected readonly layout = inject(CompactLayoutService);
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);

  protected readonly indicator = this.sync.indicator;

  protected readonly compact = this.layout.compact;
  /** On a phone "Link a device" is a page of its own: the pairing mode only opens there. */
  protected readonly pairingPage = computed(() => this.compact() && this.layout.pairingPage() !== null);
  protected readonly scanning = computed(() => this.layout.pairingPage() === 'scan');
  protected readonly titleKey = computed<TranslationKey>(() => {
    if (this.scanning()) {
      return 'sync.scan.title';
    }
    return this.pairingPage() ? 'sync.screen.pair' : 'sync.screen.title';
  });
  protected readonly returned = signal(false);
  private readonly deviceCount = computed(() => this.sync.trustedDevices().length);

  constructor() {
    // Once linked, back to the devices: the new one is there
    let known = this.deviceCount();
    effect(() => {
      const count = this.deviceCount();
      if (count > known) {
        untracked(() => this.layout.setPairing(null));
      }
      known = count;
    });
  }

  ngOnDestroy(): void {
    this.layout.setPairing(null);
  }

  protected openPairing(): void {
    this.returned.set(true);
    this.layout.setPairing('link');
  }

  protected back(): void {
    if (this.layout.pairingPage() !== null) {
      this.layout.leavePairingPage();
    } else {
      this.close();
    }
  }

  protected close(): void {
    this.sync.closeScreen();
  }

  /** A dialog opened over the screen (removing a device, receiving a profile) takes the key: it closes alone. */
  protected onEscape(): void {
    if (this.sync.profileOffer() === null && !this.host.nativeElement.querySelector('app-confirm-dialog')) {
      this.back();
    }
  }
}
