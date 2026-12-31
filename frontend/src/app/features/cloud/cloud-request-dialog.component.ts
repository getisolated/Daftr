import { ChangeDetectionStrategy, Component, inject, input, signal } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { CloudRequest } from '../../core/models/cloud.model';
import { CloudService } from '../../core/services/cloud.service';

/**
 * A device of the local network can receive this cloud: give it access? It opens by itself, so nothing takes the
 * focus: a key typed in a note must not answer it. "Later" keeps the question in the settings.
 */
@Component({
  selector: 'app-cloud-request-dialog',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '(document:keydown.escape)': 'later()' },
  template: `
    <div class="backdrop"></div>
    <form class="dialog" role="alertdialog" aria-modal="true" [attr.aria-label]="i18n.t('cloud.request.title', { name: request().deviceName })" (submit)="submit($event)">
      <h2 class="title">{{ i18n.t('cloud.request.title', { name: request().deviceName }) }}</h2>
      <p class="message">{{ i18n.t('cloud.request.message') }}</p>
      @if (needsPassword()) {
        <label class="field">
          {{ i18n.t('cloud.request.password') }}
          <input class="input" type="password" autocomplete="current-password" [value]="password()" (input)="password.set($any($event.target).value)" />
        </label>
      }
      @if (error(); as message) {
        <p class="error" role="alert">{{ message }}</p>
      }
      <div class="actions">
        <button class="btn" type="submit" [disabled]="busy() || (needsPassword() && !password())">{{ i18n.t('cloud.link.allow') }}</button>
        <button class="btn secondary" type="button" [disabled]="busy()" (click)="answer(false)">{{ i18n.t('cloud.link.refuse') }}</button>
        <button class="btn secondary" type="button" [disabled]="busy()" (click)="later()">{{ i18n.t('cloud.request.later') }}</button>
      </div>
    </form>
  `,
  styleUrls: ['../profiles/profile-dialog.scss'],
})
export class CloudRequestDialogComponent {
  protected readonly i18n = inject(I18nService);
  private readonly cloud = inject(CloudService);

  readonly request = input.required<CloudRequest>();

  protected readonly needsPassword = this.cloud.passwordRequired;
  protected readonly password = signal('');
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);

  protected submit(event: Event): void {
    event.preventDefault();

    if (!this.busy()) {
      void this.answer(true);
    }
  }

  protected later(): void {
    this.cloud.postponeRequest(this.request().deviceKey);
  }

  protected async answer(accept: boolean): Promise<void> {
    this.busy.set(true);
    this.error.set(null);

    try {
      await this.cloud.answerRequest(this.request().deviceKey, accept, accept && this.needsPassword() ? this.password() : null);
    } catch (error) {
      this.error.set(this.cloud.errorMessage(error));
    } finally {
      this.busy.set(false);
      this.password.set('');
    }
  }
}
