import { ChangeDetectionStrategy, Component, computed, inject } from '@angular/core';
import { I18nService } from '../../core/i18n/i18n.service';
import { QUICK_NOTES_TAB_ID } from '../../core/models/note.model';
import { CompactLayoutService } from '../../core/services/compact-layout.service';
import { NotesService } from '../../core/services/notes.service';
import { TabsService } from '../../core/services/tabs.service';
import { previewLines } from '../../core/utils/mobile.util';
import { noteDisplayTitle } from '../../core/utils/note-title.util';
import { SwipeAwayDirective } from '../../shared/ui/swipe-away.directive';

const PREVIEW_LINE_COUNT = 6;

/** The open tabs of a phone, as a page of cards: the home page first, then one card per tab. */
@Component({
  selector: 'app-mobile-tabs',
  standalone: true,
  imports: [SwipeAwayDirective],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <header>
      <button type="button" class="back" [attr.aria-label]="i18n.t('workspace.mobile.back')" (click)="layout.setTabs(false)">
        <svg width="22" height="22" viewBox="0 0 24 24"><path d="m15 18-6-6 6-6"/></svg>
      </button>
      <h1>{{ i18n.t('workspace.mobile.tabs') }}</h1>
    </header>
    <div class="cards">
      <button type="button" class="card home" [class.active]="tabs.activeNoteId() === null" (click)="goHome()">
        <svg width="28" height="28" viewBox="0 0 24 24"><path d="m3 11 9-8 9 8v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/></svg>
        <span>{{ i18n.t('workspace.tabs.home') }}</span>
      </button>
      @for (card of cards(); track card.noteId; let i = $index) {
        <div class="card" appSwipeAway animate.leave="card-leave" (swipedAway)="close(card.noteId)" [class.active]="tabs.activeNoteId() === card.noteId">
          <button type="button" class="open" (click)="tabs.setActiveIndex(i)">
            <span class="card-title">{{ card.title }}</span>
            <span class="card-preview">
              @for (line of card.lines; track $index) { <span>{{ line }}</span> }
            </span>
          </button>
          <button type="button" class="close" [attr.aria-label]="i18n.t('workspace.tabs.closeTab')" (click)="tabs.closeTab(i)">
            <svg width="16" height="16" viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18"/></svg>
          </button>
        </div>
      }
    </div>
    @if (cards().length > 0) {
      <button type="button" class="close-all" (click)="tabs.closeAll()">{{ i18n.t('workspace.tabs.closeAll') }}</button>
    } @else {
      <p>{{ i18n.t('workspace.mobile.noTabs') }}</p>
    }
  `,
  styles: [`
    :host {
      position: fixed; inset: 0; z-index: 900; display: flex; flex-direction: column;
      background: var(--daftr-bg); color: var(--daftr-text-strong); font-family: system-ui, sans-serif; user-select: none;
    }
    button { border: none; background: none; color: inherit; font: inherit; padding: 0; text-align: left; }
    svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
    header { display: flex; align-items: center; flex: none; height: 56px; padding: 0 4px; }
    h1 { margin: 0; padding: 0 4px; font-size: 20px; font-weight: 700; }
    .back { display: flex; align-items: center; justify-content: center; width: 44px; height: 48px; }
    .cards { flex: 1; min-height: 0; overflow-y: auto; display: grid; grid-template-columns: 1fr 1fr; grid-auto-rows: 172px; gap: 12px; padding: 8px 16px 16px; }
    .card { position: relative; display: flex; min-width: 0; overflow: hidden; border: 1px solid var(--daftr-border-soft); border-radius: 14px; background: var(--daftr-bg-panel); }
    .card.active { border-color: var(--daftr-accent); box-shadow: 0 0 0 1px var(--daftr-accent); }
    .card.home { flex-direction: column; align-items: center; justify-content: center; gap: 10px; font-size: 15px; font-weight: 600; }
    .open { display: flex; flex-direction: column; flex: 1; min-width: 0; gap: 8px; padding: 12px; }
    .card-title { padding-right: 28px; font-size: 14px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .card-preview { display: flex; flex-direction: column; gap: 4px; min-width: 0; color: var(--daftr-text-dimmed); font-size: 11.5px; line-height: 1.35; }
    .card-preview span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .close { position: absolute; top: 0; right: 0; display: flex; align-items: center; justify-content: center; width: 44px; height: 42px; color: var(--daftr-text-soft); }
    .close-all { flex: none; height: 56px; text-align: center; color: var(--daftr-danger); font-size: 15px; font-weight: 600; border-top: 1px solid var(--daftr-border-subtle); }
    p { margin: 0; padding: 16px; text-align: center; color: var(--daftr-text-dimmed); font-size: 14px; }
  `],
})
export class MobileTabsComponent {
  protected readonly i18n = inject(I18nService);
  protected readonly layout = inject(CompactLayoutService);
  protected readonly tabs = inject(TabsService);
  private readonly notes = inject(NotesService);

  protected readonly cards = computed(() => {
    const contents = new Map(this.notes.notes().map(note => [note.id, note.content]));

    return this.tabs.tabs().map(tab => {
      const quick = tab.noteId === QUICK_NOTES_TAB_ID;
      const content = quick ? this.notes.quickNotesDocument() : contents.get(tab.noteId) ?? '';

      return {
        noteId: tab.noteId,
        title: quick ? this.i18n.t('common.quickNotes') : noteDisplayTitle(tab.title, this.i18n.t),
        lines: previewLines(content, PREVIEW_LINE_COUNT),
      };
    });
  });

  /** By note: other tabs may have closed while the card was sliding away. */
  protected close(noteId: number): void {
    const index = this.tabs.tabs().findIndex(tab => tab.noteId === noteId);
    if (index >= 0) {
      this.tabs.closeTab(index);
    }
  }

  protected goHome(): void {
    this.tabs.goHome();
    this.layout.setTabs(false);
  }
}
