import { ChangeDetectionStrategy, Component, OnInit, computed, inject, input, signal } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { CloudService } from '../../core/services/cloud.service';
import { recoveryKeyLines } from '../../core/utils/cloud.util';
import { CheckboxComponent } from '../../shared/ui/checkbox.component';
import { FocusSelectDirective } from '../../shared/ui/focus-select.directive';

/**
 * Shows the recovery key of the profile, after its password when it has one. For a new cloud (`fresh`), it only closes
 * once the user says the key is saved: Escape does nothing.
 */
@Component({
  selector: 'app-cloud-recovery-dialog',
  standalone: true,
  imports: [CheckboxComponent, FocusSelectDirective],
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { '(document:keydown.escape)': 'onEscape()' },
  template: `
    <div class="backdrop"></div>
    <form class="dialog" role="dialog" aria-modal="true" [attr.aria-label]="i18n.t('cloud.recovery.title')" (submit)="submit($event)">
      <h2 class="title">{{ i18n.t('cloud.recovery.title') }}</h2>
      @if (fresh()) {
        <p class="message">{{ i18n.t('cloud.recovery.new') }}</p>
      }
      @if (key()) {
        @if (!fresh()) {
          <p class="message">{{ i18n.t('cloud.recovery.shown') }}</p>
        }
        <div class="secret">
          @for (line of lines(); track $index) {
            <div>{{ line }}</div>
          }
        </div>
        <button class="btn secondary" type="button" (click)="copy()">{{ i18n.t(copied() ? 'cloud.recovery.copied' : 'cloud.recovery.copy') }}</button>
        @if (fresh()) {
          <app-checkbox [checked]="saved()" (checkedChange)="saved.set($event)">{{ i18n.t('cloud.recovery.saved') }}</app-checkbox>
        }
      } @else if (needsPassword()) {
        <p class="message">{{ i18n.t('cloud.recovery.password') }}</p>
        <label class="field">
          {{ i18n.t('profiles.prompt.password') }}
          <input class="input" type="password" appFocusSelect autocomplete="current-password" [value]="password()" (input)="password.set($any($event.target).value)" />
        </label>
      }
      @if (error(); as message) {
        <p class="error" role="alert">{{ message }}</p>
      }
      <div class="actions">
        @if (key()) {
          <button class="btn" type="button" [disabled]="!closable()" (click)="close()">{{ i18n.t('cloud.recovery.done') }}</button>
        } @else {
          <button class="btn" type="submit" [disabled]="busy() || (needsPassword() && !password())">{{ i18n.t('cloud.recovery.show') }}</button>
          @if (closable()) {
            <button class="btn secondary" type="button" (click)="close()">{{ i18n.t('cloud.recovery.close') }}</button>
          }
        }
      </div>
    </form>
  `,
  styleUrls: ['../profiles/profile-dialog.scss', './cloud-dialog.scss'],
})
export class CloudRecoveryDialogComponent implements OnInit {
  protected readonly i18n = inject(I18nService);
  private readonly cloud = inject(CloudService);

  /** The cloud was just created: the key was never seen. */
  readonly fresh = input(false);

  protected readonly needsPassword = this.cloud.passwordRequired;
  protected readonly key = signal<string | null>(null);
  protected readonly lines = computed(() => recoveryKeyLines(this.key() ?? ''));
  protected readonly password = signal('');
  protected readonly saved = signal(false);
  protected readonly copied = signal(false);
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  /** A key that cannot be read (`error`) must not trap the user: it stays available in the settings. */
  protected readonly closable = computed(() => !this.fresh() || this.saved() || (this.key() === null && this.error() !== null));

  ngOnInit(): void {
    if (!this.needsPassword()) {
      void this.show();
    }
  }

  protected submit(event: Event): void {
    event.preventDefault();

    if (this.key() === null && !this.busy()) {
      void this.show();
    }
  }

  protected async copy(): Promise<void> {
    try {
      await navigator.clipboard.writeText(this.key() ?? '');
      this.copied.set(true);
    } catch (error) {
      this.error.set(this.cloud.errorMessage(error));
    }
  }

  protected onEscape(): void {
    if (this.closable()) {
      this.close();
    }
  }

  protected close(): void {
    this.cloud.closeDialog();
  }

  private async show(): Promise<void> {
    this.busy.set(true);
    this.error.set(null);

    try {
      this.key.set(await this.cloud.recoveryKey(this.needsPassword() ? this.password() : null));
      this.password.set('');
    } catch (error) {
      this.error.set(this.cloud.errorMessage(error));
    } finally {
      this.busy.set(false);
    }
  }
}
