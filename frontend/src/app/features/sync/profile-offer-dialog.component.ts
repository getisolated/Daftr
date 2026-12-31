import { AfterViewInit, ChangeDetectionStrategy, Component, ElementRef, computed, inject, input, linkedSignal, signal, viewChild } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { ProfileOffer } from '../../core/models/sync.model';
import { ProfilesService } from '../../core/services/profiles.service';
import { SyncService } from '../../core/services/sync.service';
import { profileDisplayName } from '../../core/utils/profile.util';

/** Where a received profile goes. */
type OfferChoice = 'new' | 'current';

/**
 * A linked device shares a profile: asks whether it goes into a new profile of the same name or into the current one.
 * Nothing is received before the answer; closing (Escape, backdrop, "Later") keeps the proposal for the next time the
 * "Synchronization" screen opens.
 */
@Component({
  selector: 'app-profile-offer-dialog',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    '(document:keydown.escape)': 'postpone()',
  },
  template: `
    <div class="backdrop" (click)="postpone()"></div>
    <form #dialog class="dialog" role="dialog" aria-modal="true" tabindex="-1" [attr.aria-label]="title()" (submit)="submit($event)">
      <h2 class="title">{{ title() }}</h2>
      <p class="message">{{ i18n.t('sync.offer.message', { device: offer().device.name }) }}</p>

      <label class="choice" [class.selected]="choice() === 'new'">
        <input type="radio" name="offer-choice" [checked]="choice() === 'new'" [disabled]="busy()" (change)="choice.set('new')" />
        <span class="text">
          <span class="name">{{ i18n.t('sync.offer.new', { name: offer().name }) }}</span>
          <span class="hint">{{ i18n.t('sync.offer.newHint') }}</span>
        </span>
      </label>
      @if (currentName(); as name) {
        <label class="choice" [class.selected]="choice() === 'current'">
          <input type="radio" name="offer-choice" [checked]="choice() === 'current'" [disabled]="busy()" (change)="choice.set('current')" />
          <span class="text">
            <span class="name">{{ i18n.t('sync.offer.current', { name }) }}</span>
            <span class="hint">{{ i18n.t('sync.offer.currentHint') }}</span>
          </span>
        </label>
      }

      @if (error(); as message) {
        <p class="error" role="alert">{{ message }}</p>
      }
      <div class="actions">
        <button class="btn" type="submit" [disabled]="busy()">{{ i18n.t('sync.offer.confirm') }}</button>
        <button class="btn secondary" type="button" [disabled]="busy()" (click)="postpone()">{{ i18n.t('sync.offer.later') }}</button>
      </div>
    </form>
  `,
  styleUrls: ['../profiles/profile-dialog.scss'],
  styles: [`
    .dialog { outline: none; }
    .choice {
      display: flex;
      align-items: flex-start;
      gap: 10px;
      padding: 10px 12px;
      border: 1px solid var(--daftr-border);
      border-radius: 6px;
      cursor: pointer;
    }
    .choice:hover { background: rgba(var(--daftr-hover-rgb), 0.04); }
    .choice.selected { border-color: var(--daftr-accent); }
    .choice input { flex: none; margin: 2px 0 0; accent-color: var(--daftr-accent); }
    .text { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
    .name { font-size: 12.5px; color: var(--daftr-text-strong); overflow-wrap: anywhere; }
  `],
})
export class ProfileOfferDialogComponent implements AfterViewInit {
  protected readonly i18n = inject(I18nService);
  private readonly sync = inject(SyncService);
  private readonly profiles = inject(ProfilesService);
  private readonly dialog = viewChild.required<ElementRef<HTMLElement>>('dialog');

  readonly offer = input.required<ProfileOffer>();
  /** The current profile when it can receive the offer; `null` when it is already synchronized. */
  readonly currentProfileId = input.required<string | null>();

  protected readonly title = computed(() => this.i18n.t('sync.offer.title', { name: this.offer().name }));
  protected readonly currentName = computed(() => {
    const profile = this.profiles.profiles().find(candidate => candidate.id === this.currentProfileId());
    return profile ? profileDisplayName(profile, this.i18n.t) : null;
  });
  /** The harmless choice first, again for each offer and when the current profile can no longer receive it. */
  protected readonly choice = linkedSignal<string, OfferChoice>({
    source: () => `${this.offer().device.key}|${this.offer().spaceId}|${this.currentProfileId()}`,
    computation: () => 'new',
  });
  protected readonly busy = signal(false);
  protected readonly error = signal<string | null>(null);

  ngAfterViewInit(): void {
    // The dialog comes by itself, maybe while typing: it takes the focus, but on no control a key could activate
    this.dialog().nativeElement.focus();
  }

  protected postpone(): void {
    if (!this.busy()) {
      this.error.set(null);
      this.sync.postponeProfileOffer(this.offer());
    }
  }

  protected async submit(event: Event): Promise<void> {
    event.preventDefault();
    this.busy.set(true);
    this.error.set(null);

    try {
      await this.sync.answerProfileOffer(this.offer(), this.choice() === 'current' ? this.currentProfileId() : null);
    } catch (error) {
      this.error.set(this.sync.errorMessage(error));
    } finally {
      this.busy.set(false);
    }
  }
}
