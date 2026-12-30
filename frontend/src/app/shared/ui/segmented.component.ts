import { ChangeDetectionStrategy, Component, input, output } from '@angular/core';

export interface SegmentedOption {
  value: string;
  label: string;
}

let nextGroup = 0;

/** Short list of exclusive choices, all visible at once. Native radios: arrow keys and screen readers work by themselves. */
@Component({
  selector: 'app-segmented',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { role: 'radiogroup', '[attr.aria-label]': 'label()' },
  template: `
    @for (option of options(); track option.value) {
      <label class="segment" [class.selected]="option.value === value()">
        <input
          class="native"
          type="radio"
          [name]="group"
          [value]="option.value"
          [checked]="option.value === value()"
          (change)="valueChange.emit(option.value)"
        />
        {{ option.label }}
      </label>
    }
  `,
  styleUrls: ['./segmented.component.scss'],
})
export class SegmentedComponent {
  public readonly value = input('');
  public readonly options = input<SegmentedOption[]>([]);
  public readonly label = input<string | null>(null);
  public readonly valueChange = output<string>();

  protected readonly group = `segmented-${nextGroup++}`;
}
