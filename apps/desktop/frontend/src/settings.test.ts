import { describe, expect, it } from 'vitest';
import { messagesFromItems, reasoningTokens } from './settings';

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

describe('messagesFromItems with tools (PB-053)', () => {
  const it_ = (seq: number, kind: string, content: string, refs?: string[]) => ({
    id: `itm_${seq}`,
    seq,
    conversationId: 'c',
    runId: `r${seq}`,
    turn: 1,
    kind: kind as import('./settings').LedgerItemKind,
    content,
    tokenEstimate: 1,
    refs,
    createdAt: seq,
  });

  it('attaches calls to their reply and results to their calls', () => {
    const messages = messagesFromItems([
      it_(1, 'user_message', 'fix it'),
      it_(2, 'assistant_message', 'Looking.'),
      it_(
        3,
        'tool_call',
        JSON.stringify([
          { id: 'c1', function_name: 'read_file', arguments: { path: 'a.rs' } },
          { id: 'c2', function_name: 'run_command', arguments: { command: 'cargo test' } },
        ]),
        ['c1', 'c2'],
      ),
      it_(4, 'tool_result', 'fn a() {}', ['c1', 'read_file']),
      it_(5, 'tool_result', 'exit code 1\nerror', ['c2', 'run_command']),
      it_(6, 'assistant_message', 'Done.'),
    ]);
    expect(messages).toHaveLength(3);
    expect(messages[1].tools).toEqual([
      { id: 'c1', name: 'read_file', args: '{"path":"a.rs"}', result: 'fn a() {}', failed: false },
      {
        id: 'c2',
        name: 'run_command',
        args: '{"command":"cargo test"}',
        result: 'exit code 1\nerror',
        failed: true,
      },
    ]);
    expect(messages[2].tools).toBeUndefined();
  });
});
