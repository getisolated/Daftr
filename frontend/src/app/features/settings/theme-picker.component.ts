import { ChangeDetectionStrategy, Component, input, output } from '@angular/core';
import { SegmentedOption } from '../../shared/ui/segmented.component';

let nextGroup = 0;

/** Themes as miniatures of the app, each drawn with its own colors (`data-theme-preview`, see styles.scss). */
@Component({
  selector: 'app-theme-picker',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { role: 'radiogroup', '[attr.aria-label]': 'label()' },
  template: `
    @for (option of options(); track option.value) {
      <label class="tile" [class.selected]="option.value === value()">
        <input
          class="native"
          type="radio"
          [name]="group"
          [value]="option.value"
          [checked]="option.value === value()"
          (change)="valueChange.emit(option.value)"
        />
        <span class="preview">
          <!-- "System" shows its two themes, side by side -->
          @for (theme of themesOf(option.value); track $index) {
            <span class="page" [attr.data-theme-preview]="theme">
              <span class="side"></span>
              <span class="text">
                <span class="line heading"></span>
                <span class="line"></span>
                <span class="line short"></span>
                <span class="line accent"></span>
              </span>
            </span>
          }
        </span>
        <span class="name">{{ option.label }}</span>
      </label>
    }
  `,
  styleUrls: ['./theme-picker.component.scss'],
})
export class ThemePickerComponent {
  public readonly value = input('');
  public readonly options = input<SegmentedOption[]>([]);
  public readonly label = input<string | null>(null);
  /** Themes "System" switches between: light, then dark. */
  public readonly systemThemes = input<readonly string[]>(['light', 'dark']);
  public readonly valueChange = output<string>();

  protected readonly group = `theme-picker-${nextGroup++}`;

  protected themesOf(value: string): readonly string[] {
    return value === 'system' ? this.systemThemes() : [value];
  }
}
