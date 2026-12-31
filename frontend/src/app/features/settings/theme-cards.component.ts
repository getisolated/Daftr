import { ChangeDetectionStrategy, Component, computed, inject, input, output } from '@angular/core';
import { SettingsService } from '../../core/services/settings.service';

/** Themes as small pages drawn in their own colors (`.theme-swatch` in styles.scss), instead of a list of names. */
@Component({
  selector: 'app-theme-cards',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @for (option of options(); track option.value) {
      <button type="button" role="radio" class="theme" [class.active]="option.value === value()" [attr.aria-checked]="option.value === value()" (click)="valueChange.emit(option.value)">
        <span class="page">
          @for (theme of themesOf(option.value); track $index) {
            <span class="theme-swatch" [attr.data-theme]="theme">
              <span class="bar"></span>
              <span class="heading"></span>
              <span class="line"></span>
              <span class="line short"></span>
              <span class="accent"></span>
            </span>
          }
        </span>
        <span class="name">{{ option.label }}</span>
      </button>
    }
  `,
  host: { role: 'radiogroup' },
  styles: [`
    :host { display: grid; grid-template-columns: repeat(3, 1fr); gap: 14px 10px; padding-top: 6px; }
    .theme { display: flex; flex-direction: column; align-items: stretch; gap: 7px; min-width: 0; padding: 0; border: none; background: none; color: var(--daftr-text); font: inherit; }
    .page { display: flex; height: 92px; overflow: hidden; border: 1px solid var(--daftr-border); border-radius: 12px; }
    .theme.active .page { border-color: var(--daftr-accent); box-shadow: 0 0 0 1.5px var(--daftr-accent); }
    .name { font-size: 12.5px; line-height: 1.25; text-align: center; }
    .theme.active .name { color: var(--daftr-accent-text); font-weight: 600; }
    .theme-swatch { position: relative; flex: 1; min-width: 0; overflow: hidden; background: var(--daftr-bg); }
    .theme-swatch span { position: absolute; left: 9px; border-radius: 3px; }
    .theme-swatch .bar { inset: 0 0 auto 0; height: 16px; border-radius: 0; background: var(--daftr-bg-panel); border-bottom: 1px solid var(--daftr-border-soft); }
    .theme-swatch .heading { top: 27px; width: 55%; height: 7px; background: var(--daftr-syntax-heading); }
    .theme-swatch .line { top: 42px; width: 72%; height: 4px; background: var(--daftr-text); opacity: 0.75; }
    .theme-swatch .short { top: 52px; width: 45%; }
    .theme-swatch .accent { left: auto; right: 8px; bottom: 8px; width: 16px; height: 16px; border-radius: 5px; background: var(--daftr-accent); }
  `],
})
export class ThemeCardsComponent {
  private readonly settings = inject(SettingsService).settings;

  readonly value = input('');
  readonly options = input<{ value: string; label: string }[]>([]);
  readonly valueChange = output<string>();

  /** "System" shows both themes it goes between, side by side. */
  private readonly systemThemes = computed(() => [this.settings().preferredLightTheme, this.settings().preferredDarkTheme]);

  protected themesOf(value: string): string[] {
    return value === 'system' ? this.systemThemes() : [value];
  }
}
