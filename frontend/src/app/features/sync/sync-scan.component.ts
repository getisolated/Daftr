import { ChangeDetectionStrategy, Component, DestroyRef, inject, output, signal } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { BarcodeScannerService } from '../../core/services/barcode-scanner.service';
import { SyncService } from '../../core/services/sync.service';

/** The camera shows behind the webview: while it runs, only this page is drawn (`styles.scss`). */
const SCANNING_CLASS = 'scanning';
/** A QR code that is not one of Daftr is still in front of the camera: its message stays a moment before the next try. */
const INVALID_QR_PAUSE_MS = 1800;
const INVALID_QR = 'invalid_qr';

type ScanStep = 'opening' | 'scanning' | 'linking' | 'denied' | 'failed';

/** "Scan the QR code" of a phone: reads the code shown by the other device and links to it. */
@Component({
  selector: 'app-sync-scan',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @switch (step()) {
      @case ('denied') {
        <div class="message">
          <span class="badge" aria-hidden="true">
            <svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m2 2 20 20M9.5 4h5L16 6.5h4A1.5 1.5 0 0 1 21.5 8v9.5M18 20H4a1.5 1.5 0 0 1-1.5-1.5V8A1.5 1.5 0 0 1 4 6.5h2.5M9.3 10.3a3.8 3.8 0 0 0 5.4 5.4"/></svg>
          </span>
          <h3>{{ i18n.t('sync.scan.denied') }}</h3>
          <p>{{ i18n.t('sync.scan.deniedHint') }}</p>
          <button class="btn" type="button" (click)="openSettings()">{{ i18n.t('sync.scan.openSettings') }}</button>
        </div>
      }
      @case ('failed') {
        <div class="message">
          <p class="error" role="alert">{{ error() }}</p>
          <button class="btn" type="button" (click)="start()">{{ i18n.t('sync.pairing.retry') }}</button>
        </div>
      }
      @default {
        <div class="view" [class.closed]="step() !== 'scanning'">
          <span class="frame" aria-hidden="true"><i></i><i></i><i></i><i></i></span>
          <p class="instructions">{{ i18n.t(step() === 'linking' ? 'sync.pairing.connecting' : 'sync.scan.instructions') }}</p>
          @if (error(); as message) {
            <p class="invalid" role="alert">{{ message }}</p>
          }
        </div>
      }
    }
    <button class="link" type="button" [disabled]="step() === 'linking'" (click)="enterCode.emit()">{{ i18n.t('sync.pairing.enterCode') }}</button>
  `,
  styleUrls: ['./sync-screen-ui.scss'],
  styles: [`
    :host { display: flex; flex: 1; flex-direction: column; min-height: 0; }
    .view { position: relative; display: flex; flex: 1; flex-direction: column; align-items: center; justify-content: center; gap: 28px; padding: 24px; }
    /* No camera behind: the page would show through */
    .view.closed { background: #15171b; }
    .frame { position: relative; width: min(62vw, 260px); aspect-ratio: 1; }
    .frame i { position: absolute; width: 44px; height: 44px; border: 4px solid #fff; }
    .frame i:nth-child(1) { top: 0; left: 0; border-right: none; border-bottom: none; border-top-left-radius: 14px; }
    .frame i:nth-child(2) { top: 0; right: 0; border-left: none; border-bottom: none; border-top-right-radius: 14px; }
    .frame i:nth-child(3) { bottom: 0; left: 0; border-right: none; border-top: none; border-bottom-left-radius: 14px; }
    .frame i:nth-child(4) { bottom: 0; right: 0; border-left: none; border-top: none; border-bottom-right-radius: 14px; }
    .instructions { max-width: 300px; margin: 0; padding: 8px 14px; border-radius: 12px; background: rgba(0, 0, 0, 0.55); color: #fff; font-size: 15px; line-height: 1.45; text-align: center; }
    .invalid { position: absolute; bottom: 24px; margin: 0; padding: 8px 16px; border-radius: 18px; background: #b3261e; color: #fff; font-size: 14px; }
    .message { display: flex; flex: 1; flex-direction: column; align-items: center; justify-content: center; gap: 16px; padding: 24px; text-align: center; background: var(--daftr-bg); }
    .message h3 { margin: 0; font-size: 18px; color: var(--daftr-text-strong); }
    .message p { max-width: 320px; margin: 0; font-size: 15px; line-height: 1.5; color: var(--daftr-text-soft); }
    .message .error { color: var(--daftr-danger); }
    .badge { display: flex; align-items: center; justify-content: center; width: 72px; height: 72px; border-radius: 50%; background: rgba(var(--daftr-hover-rgb), 0.08); color: var(--daftr-text-soft); }
    .link { align-self: stretch; min-height: 60px; margin: 0; background: var(--daftr-bg); }
  `],
})
export class SyncScanComponent {
  protected readonly i18n = inject(I18nService);
  private readonly scanner = inject(BarcodeScannerService);
  private readonly sync = inject(SyncService);

  readonly linked = output<void>();
  readonly enterCode = output<void>();

  protected readonly step = signal<ScanStep>('opening');
  protected readonly error = signal<string | null>(null);
  private destroyed = false;

  constructor() {
    const onVisible = (): void => { void this.recheckPermission(); };
    document.addEventListener('visibilitychange', onVisible);
    inject(DestroyRef).onDestroy(() => {
      this.destroyed = true;
      document.removeEventListener('visibilitychange', onVisible);
      this.closeCamera();
    });
    void this.start();
  }

  protected async start(): Promise<void> {
    this.error.set(null);
    this.step.set('opening');

    try {
      if (await this.scanner.requestPermission() === 'denied') {
        this.step.set('denied');
        return;
      }
      while (!this.destroyed && !await this.scanOnce()) {
        await new Promise(resolve => setTimeout(resolve, INVALID_QR_PAUSE_MS));
        this.error.set(null);
      }
    } catch (error) {
      if (!this.destroyed) {
        this.error.set(this.sync.errorMessage(error));
        this.step.set('failed');
      }
    }
  }

  protected openSettings(): void {
    void this.scanner.openAppSettings();
  }

  /** Reads one code and links to its device; false when it is not a code of Daftr. */
  private async scanOnce(): Promise<boolean> {
    const content = await this.readCode();

    if (this.destroyed) {
      return true;
    }
    this.step.set('linking');

    try {
      await this.sync.pairWithQr(content);
      if (!this.destroyed) {
        this.linked.emit();
      }
      return true;
    } catch (error) {
      if (!(error instanceof Error) || error.message !== INVALID_QR) {
        throw error;
      }
      this.error.set(this.sync.errorMessage(error));
      return false;
    }
  }

  private async readCode(): Promise<string> {
    this.step.set('scanning');
    document.documentElement.classList.add(SCANNING_CLASS);

    try {
      return await this.scanner.scanQrCode();
    } finally {
      document.documentElement.classList.remove(SCANNING_CLASS);
    }
  }

  private closeCamera(): void {
    if (this.step() === 'scanning') {
      void this.scanner.cancel();
    }
  }

  /** Back from the settings of the system with the permission given. */
  private async recheckPermission(): Promise<void> {
    if (document.visibilityState === 'visible' && this.step() === 'denied' && await this.scanner.hasPermission()) {
      await this.start();
    }
  }
}
