/**
 * Whether the user is the one scrolling a pane. Side by side, the preview only leads the editor then: its scroll also
 * moves by itself (rendering replaced on each edit, diagrams and images loading), and following it would take the view
 * away from the caret while typing.
 */
export class ScrollLead {
  private leading = false;

  /** Gesture of the user on the pane (wheel, pointer, touch, keyboard). */
  public take(): void {
    this.leading = true;
  }

  /** The app renders or scrolls the pane itself. */
  public release(): void {
    this.leading = false;
  }

  public isUserScroll(): boolean {
    return this.leading;
  }
}
