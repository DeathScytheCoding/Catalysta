import { describe, expect, it } from 'vitest';
import { reasoningTokens } from './settings';

describe('reasoningTokens', () => {
  it('reserves a share of the window, up to the level cap (mirrors budget.rs, D-058)', () => {
    expect(reasoningTokens('high', 32_768)).toBe(4_096);
    expect(reasoningTokens('high', 131_072)).toBe(8_192);
    expect(reasoningTokens('medium', 16_384)).toBe(1_024);
    expect(reasoningTokens('low', 16_384)).toBe(256);
  });

  it('falls back to the cap when the window is unknown', () => {
    expect(reasoningTokens('high', null)).toBe(8_192);
    expect(reasoningTokens('medium', 0)).toBe(2_048);
  });
});
