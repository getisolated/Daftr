import { ChangeDetectionStrategy, Component, OnInit, computed, inject, signal } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { CloudService } from '../../core/services/cloud.service';
import { cloudReason } from '../../core/utils/cloud.util';
import { svgDataUrl } from '../../core/utils/sync.util';
import { FocusSelectDirective } from '../../shared/ui/focus-select.directive';

/**
 * "Link a device": the QR code (phone) or the link to paste (computer), then the device that asks, with the code it
 * must show too. Nothing is given before "Allow".
 */
@Component({
  selector: 'app-cloud-link-dialog',
  standalone: true,
  imports: [FocusSelectDirective],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '(document:keydown.escape)': 'close()' },
  template: `
    <div class="backdrop"></div>
    <div class="dialog" role="dialog" aria-modal="true" [attr.aria-label]="i18n.t('cloud.link.title')">
      <h2 class="title">{{ i18n.t('cloud.link.title') }}</h2>
      @if (step(); as current) {
        @switch (current.step) {
          @case ('opening') {
            <p class="message">{{ i18n.t('cloud.link.opening') }}</p>
          }
          @case ('waiting') {
            @if (current.replaced) {
              <p class="error" role="alert">{{ i18n.t('cloud.link.replaced') }}</p>
            }
            @if (copyMode()) {
              <p class="message">{{ i18n.t('cloud.link.paste') }}</p>
              <button class="btn" type="button" (click)="copyLink(current.uri)">{{ i18n.t(copied() ? 'cloud.recovery.copied' : 'cloud.link.copy') }}</button>
            } @else {
              <p class="message">{{ i18n.t('cloud.link.scan') }}</p>
              <img class="qr" [src]="qrOf(current.qrSvg)" [alt]="i18n.t('cloud.link.qrAlt')" />
            }
            <button class="link" type="button" (click)="start(!copyMode())">{{ i18n.t(copyMode() ? 'cloud.link.useQr' : 'cloud.link.useCopy') }}</button>
          }
          @case ('requested') {
            <p class="message">{{ i18n.t('cloud.link.requested', { name: current.name }) }}</p>
            <p class="message">{{ i18n.t('cloud.link.compare') }}</p>
            <div class="code">{{ current.code }}</div>
          }
          @case ('linked') {
            <p class="message">{{ i18n.t('cloud.link.linked', { name: current.name }) }}</p>
          }
          @case ('failed') {
            <p class="error" role="alert">{{ reasonOf(current.reason) }}</p>
          }
        }
      } @else if (needsPassword()) {
        <form id="cloud-link-password" (submit)="submitPassword($event)">
          <p class="message">{{ i18n.t('cloud.link.password') }}</p>
          <label class="field">
            {{ i18n.t('profiles.prompt.password') }}
            <input class="input" type="password" appFocusSelect autocomplete="current-password" [value]="password()" (input)="password.set($any($event.target).value)" />
          </label>
        </form>
      }
      @if (error(); as message) {
        <p class="error" role="alert">{{ message }}</p>
      }
      <div class="actions">
        @if (step()?.step === 'requested') {
          <button class="btn" type="button" [disabled]="busy()" (click)="answer(true)">{{ i18n.t('cloud.link.allow') }}</button>
          <button class="btn secondary" type="button" [disabled]="busy()" (click)="answer(false)">{{ i18n.t('cloud.link.refuse') }}</button>
        } @else if (step()?.step === 'linked') {
          <button class="btn" type="button" (click)="close()">{{ i18n.t('cloud.recovery.done') }}</button>
        } @else {
          @if (step()?.step === 'failed' || (step() === null && !needsPassword())) {
            <button class="btn" type="button" [disabled]="busy()" (click)="start(copyMode())">{{ i18n.t('cloud.link.retry') }}</button>
          } @else if (step() === null) {
            <button class="btn" type="submit" form="cloud-link-password" [disabled]="busy() || !password()">{{ i18n.t('cloud.link.continue') }}</button>
          }
          <button class="btn secondary" type="button" (click)="close()">{{ i18n.t('common.cancel') }}</button>
        }
      </div>
    </div>
  `,
  styleUrls: ['../profiles/profile-dialog.scss', './cloud-dialog.scss'],
})
export class CloudLinkDialogComponent implements OnInit {
  protected readonly i18n = inject(I18nService);
  private readonly cloud = inject(CloudService);

  protected readonly step = this.cloud.link;
  protected readonly needsPassword = this.cloud.passwordRequired;
  /** A single link to paste instead of the QR code. */
  protected readonly copyMode = signal(false);
  protected readonly password = signal('');
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  private readonly copiedUri = signal<string | null>(null);
  protected readonly copied = computed(() => {
    const step = this.step();
    return step?.step === 'waiting' && step.uri === this.copiedUri();
  });

  ngOnInit(): void {
    if (!this.needsPassword()) {
      void this.start(false);
    }
  }

  protected qrOf(svg: string): string {
    return svgDataUrl(svg);
  }

  protected reasonOf(reason: string): string {
    return cloudReason(reason, this.i18n.language());
  }

  protected submitPassword(event: Event): void {
    event.preventDefault();

    if (this.password()) {
      void this.start(this.copyMode());
    }
  }

  protected async start(copy: boolean): Promise<void> {
    this.copyMode.set(copy);
    await this.run(() => this.cloud.startLink(copy, this.needsPassword() ? this.password() : null));
  }

  protected async answer(accept: boolean): Promise<void> {
    await this.run(() => this.cloud.answerLink(accept));
  }

  protected async copyLink(uri: string): Promise<void> {
    await this.run(async () => {
      await navigator.clipboard.writeText(uri);
      this.copiedUri.set(uri);
    });
  }

  protected close(): void {
    this.cloud.closeDialog();
    this.cloud.stopLink().catch((error: unknown) => console.error('[Cloud] Link not stopped:', error));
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
