import { ChangeDetectionStrategy, Component, OnDestroy, computed, inject, signal } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { CloudService } from '../../core/services/cloud.service';
import { cloudReason } from '../../core/utils/cloud.util';

/** How the profile gets its cloud: a new one, the one of another device (link), or its own again (recovery key). */
type ConnectMode = 'new' | 'join' | 'recover';

const MODES: readonly ConnectMode[] = ['new', 'join', 'recover'];

/** Cloud settings of a profile without cloud. */
@Component({
  selector: 'app-cloud-connect',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div class="row" role="tablist">
      @for (choice of modes; track choice) {
        <button class="btn" type="button" role="tab" [class.selected]="mode() === choice" [attr.aria-selected]="mode() === choice" [disabled]="busy() || joining()" (click)="select(choice)">
          {{ labelOf(choice) }}
        </button>
      }
    </div>
    <form class="form" (submit)="submit($event)">
      @if (mode() === 'join') {
        @if (join(); as step) {
          @switch (step.step) {
            @case ('comparing') {
              <div class="hint">{{ i18n.t('cloud.join.compare') }}</div>
              <div class="code">{{ step.code }}</div>
            }
            @case ('failed') {
              <div class="error" role="alert">{{ reasonOf(step.reason) }}</div>
            }
            @default {
              <div class="hint">{{ i18n.t('cloud.join.opening') }}</div>
            }
          }
        }
        @if (!joining()) {
          <div class="hint">{{ i18n.t('cloud.join.hint') }}</div>
          <label class="input">
            {{ i18n.t('cloud.join.link') }}
            <input class="field" type="text" autocomplete="off" spellcheck="false" [value]="uri()" (input)="uri.set($any($event.target).value)" />
          </label>
        }
      } @else {
        <label class="input">
          {{ i18n.t('cloud.connect.server') }}
          <input class="field" type="text" autocomplete="off" spellcheck="false" placeholder="https://notes.example.org" [value]="server()" (input)="server.set($any($event.target).value)" />
        </label>
        <label class="input">
          {{ i18n.t('cloud.connect.token') }}
          <input class="field" type="password" autocomplete="off" [value]="token()" (input)="token.set($any($event.target).value)" />
        </label>
        <div class="hint">{{ i18n.t('cloud.connect.tokenHint') }}</div>
        @if (mode() === 'recover') {
          <label class="input">
            {{ i18n.t('cloud.connect.recovery') }}
            <input class="field mono" type="text" autocomplete="off" spellcheck="false" [value]="recovery()" (input)="recovery.set($any($event.target).value)" />
          </label>
          <div class="hint">{{ i18n.t('cloud.connect.recoveryHint') }}</div>
        }
      }
      @if (error(); as message) {
        <div class="error" role="alert">{{ message }}</div>
      }
      <div class="row actions">
        @if (joining()) {
          <button class="btn" type="button" (click)="cancelJoin()">{{ i18n.t('common.cancel') }}</button>
        } @else {
          <button class="btn primary" type="submit" [disabled]="busy() || !complete()">{{ submitLabel() }}</button>
        }
      </div>
    </form>
  `,
  styleUrls: ['../sync/sync-panel.scss', './cloud-settings.scss'],
})
export class CloudConnectComponent implements OnDestroy {
  protected readonly i18n = inject(I18nService);
  private readonly cloud = inject(CloudService);

  protected readonly modes = MODES;
  protected readonly mode = signal<ConnectMode>('new');
  protected readonly server = signal('');
  protected readonly token = signal('');
  protected readonly recovery = signal('');
  protected readonly uri = signal('');
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly join = this.cloud.join;
  /** A request is on its way: it can only be given up. */
  protected readonly joining = computed(() => this.join() !== null && this.join()?.step !== 'failed');

  protected readonly complete = computed(() => {
    if (this.mode() === 'join') {
      return this.uri().trim() !== '';
    }

    return this.server().trim() !== '' && this.token().trim() !== '' && (this.mode() === 'new' || this.recovery().trim() !== '');
  });
  protected readonly submitLabel = computed(() => {
    if (this.mode() === 'join') {
      return this.i18n.t('cloud.join.submit');
    }

    return this.i18n.t(this.busy() ? 'cloud.connect.connecting' : 'cloud.connect.submit');
  });

  ngOnDestroy(): void {
    // The code to compare is only shown here: closing the settings gives the request up
    if (this.join() !== null) {
      this.cancelJoin();
    }
  }

  protected labelOf(mode: ConnectMode): string {
    return this.i18n.t(`cloud.connect.${mode}`);
  }

  protected reasonOf(reason: string): string {
    return cloudReason(reason, this.i18n.language());
  }

  protected select(mode: ConnectMode): void {
    this.mode.set(mode);
    this.error.set(null);
  }

  protected cancelJoin(): void {
    this.cloud.stopJoin().catch((error: unknown) => console.error('[Cloud] Join not stopped:', error));
  }

  protected async submit(event: Event): Promise<void> {
    event.preventDefault();

    if (this.busy() || this.joining() || !this.complete()) {
      return;
    }

    this.busy.set(true);
    this.error.set(null);

    try {
      if (this.mode() === 'join') {
        await this.cloud.startJoin(this.uri());
      } else {
        await this.cloud.connect(this.server(), this.token(), this.mode() === 'recover' ? this.recovery() : null);
      }
    } catch (error) {
      this.error.set(this.cloud.errorMessage(error));
    } finally {
      this.busy.set(false);
    }
  }
}
