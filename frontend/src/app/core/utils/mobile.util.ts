/** Bounds of the `textSizePercent` setting: the main process clamps to the same ones (see `domain::settings`). */
export const TEXT_SIZE_MIN_PERCENT = 80;
export const TEXT_SIZE_MAX_PERCENT = 150;
export const TEXT_SIZE_STEP_PERCENT = 10;

/** Below this width a phone shows one page at a time; a tablet keeps the layout of the desktop. */
export const COMPACT_MAX_WIDTH_PX = 719;

/** Android or iOS, from the user agent: known before the first render, without any call to the main process. */
export function isMobileUserAgent(userAgent: string): boolean {
  return /Android|iPhone|iPad|iPod/i.test(userAgent);
}

/** The first lines of a note that say something, for its card in the tabs list. */
export function previewLines(content: string, count: number): string[] {
  const lines: string[] = [];

  for (const line of content.split('\n')) {
    const text = line.trim();

    if (text) {
      lines.push(text);
    }
    if (lines.length === count) {
      break;
    }
  }
  return lines;
}
