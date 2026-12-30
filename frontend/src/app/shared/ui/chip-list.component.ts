import { ChangeDetectionStrategy, Component, input, output } from '@angular/core';

/** Editable list of short names: one removable chip each, and a field that adds some (Enter, comma or leaving it). */
@Component({
  selector: 'app-chip-list',
  standalone: true,
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @for (item of items(); track item) {
      <span class="chip">
        {{ item }}
        <button type="button" class="remove" [title]="removeLabel()(item)" [attr.aria-label]="removeLabel()(item)" (click)="remove(item)">✕</button>
      </span>
    }
    <input
      class="add"
      type="text"
      spellcheck="false"
      [placeholder]="addLabel()"
      [attr.aria-label]="addLabel()"
      (keydown)="onKeydown($event)"
      (change)="add($event)"
    />
  `,
  styleUrls: ['./chip-list.component.scss'],
})
export class ChipListComponent {
  public readonly items = input<readonly string[]>([]);
  public readonly addLabel = input('');
  public readonly removeLabel = input<(item: string) => string>(item => item);
  public readonly itemsChange = output<string[]>();

  protected remove(item: string): void {
    this.itemsChange.emit(this.items().filter(other => other !== item));
  }

  protected onKeydown(event: KeyboardEvent): void {
    if (event.key === 'Enter' || event.key === ',') {
      event.preventDefault();
      this.add(event);
    }
  }

  /** A pasted list ("dist, build") adds every name at once. */
  protected add(event: Event): void {
    const field = event.target as HTMLInputElement;
    const names = field.value.split(',').map(name => name.trim()).filter(Boolean);
    field.value = '';

    if (names.some(name => !this.items().includes(name))) {
      this.itemsChange.emit([...new Set([...this.items(), ...names])]);
    }
  }
}
