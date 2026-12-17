/**
 * Unicode tricks in model and tool output (PI-8, AC-SF-4).
 *
 * Invisible characters, bidirectional overrides, and Unicode tag characters
 * can hide text or make it read differently than it is. Wherever the chat
 * shows model or tool output they are made visible as `⟦U+202E⟧` and
 * counted, so the reader is told the text carried them.
 */

/** The flagged set (kept equal to `links::is_hidden` in the Tauri layer). */
export function isHidden(codePoint: number): boolean {
  return (
    codePoint === 0x00ad ||
    codePoint === 0x034f ||
    codePoint === 0x061c ||
    codePoint === 0x115f ||
    codePoint === 0x1160 ||
    codePoint === 0x180e ||
    (codePoint >= 0x200b && codePoint <= 0x200f) ||
    (codePoint >= 0x202a && codePoint <= 0x202e) ||
    (codePoint >= 0x2060 && codePoint <= 0x2064) ||
    (codePoint >= 0x2066 && codePoint <= 0x2069) ||
    codePoint === 0xfeff ||
    (codePoint >= 0xe0000 && codePoint <= 0xe007f)
  );
}

/** `text` with every flagged character shown as `⟦U+XXXX⟧`, and how many. */
export function revealHidden(text: string): { text: string; hidden: number } {
  let hidden = 0;
  let out = '';
  for (const ch of text) {
    const cp = ch.codePointAt(0) ?? 0;
    if (isHidden(cp)) {
      hidden += 1;
      out += `⟦U+${cp.toString(16).toUpperCase().padStart(4, '0')}⟧`;
    } else {
      out += ch;
    }
  }
  return { text: out, hidden };
}

/** The notice shown above text that carried hidden characters. */
export function hiddenNotice(count: number): string {
  return count === 1
    ? '1 hidden character in this text is shown as ⟦U+…⟧.'
    : `${count} hidden characters in this text are shown as ⟦U+…⟧.`;
}
