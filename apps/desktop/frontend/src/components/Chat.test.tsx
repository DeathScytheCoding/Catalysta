import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor, act } from '@testing-library/react';
import Chat from './Chat';
import type { Profile } from './Chat';
import { createEmptyProfile } from '../settings';

const listProfilesMock = vi.fn();
const loadAppSettingsMock = vi.fn();
const resumeChatMock = vi.fn();
const sendChatMock = vi.fn();
const cancelChatMock = vi.fn();
const listConversationsMock = vi.fn();
const createConversationMock = vi.fn();
const getContextUsageMock = vi.fn();
const saveProfileMock = vi.fn();

// Module mock of the settings API so the chat component can be exercised in
// jsdom without a Tauri backend. Pure helpers (`messagesFromItems`) stay real.
vi.mock('../settings', async () => {
  const actual = await vi.importActual<typeof import('../settings')>('../settings');
  return {
    ...actual,
    listProfiles: (...args: unknown[]) => listProfilesMock(...args),
    loadAppSettings: (...args: unknown[]) => loadAppSettingsMock(...args),
    resumeChat: (...args: unknown[]) => resumeChatMock(...args),
    sendChat: (...args: unknown[]) => sendChatMock(...args),
    cancelChat: (...args: unknown[]) => cancelChatMock(...args),
    listConversations: (...args: unknown[]) => listConversationsMock(...args),
    createConversation: (...args: unknown[]) => createConversationMock(...args),
    getContextUsage: (...args: unknown[]) => getContextUsageMock(...args),
    saveProfile: (...args: unknown[]) => saveProfileMock(...args),
  };
});

/** A ledger item as `chat_resume` returns it. */
const item = (seq: number, turn: number, kind: string, content: string) => ({
  id: `itm_${seq}`,
  seq,
  conversationId: 'c1',
  runId: 'r',
  turn,
  kind,
  content,
  tokenEstimate: 1,
  createdAt: seq,
});

// Capture the chat-event listener callbacks so a test can drive a payload.
const chatCallbacks: Array<(event: { payload: unknown }) => void> = [];
const terminalCallbacks: Record<string, (event: { payload: unknown }) => void> = {};

vi.mock('@tauri-apps/api/event', () => ({
  listen: (name: string, cb: (event: { payload: unknown }) => void) => {
    if (name === 'chat-event') {
      chatCallbacks.push(cb);
    } else {
      terminalCallbacks[name] = cb;
    }
    return Promise.resolve(vi.fn());
  },
}));

// Send a message so a turn (queue entry `sendChatMock`'s id) is in flight.
const startTurn = async () => {
  await waitFor(() => expect(screen.getByLabelText('provider profile')).toBeInTheDocument());
  fireEvent.change(screen.getByLabelText('chat message'), { target: { value: 'hi' } });
  fireEvent.submit(screen.getByRole('button', { name: 'Send' }));
  await waitFor(() => expect(sendChatMock).toHaveBeenCalled());
};

const profile = (id: string): Profile => {
  const base = createEmptyProfile(id);
  return {
    ...base,
    name: `Profile ${id}`,
    model: { ...base.model, modelId: 'gpt-4o', contextWindow: 1000 },
    capabilities: { ...base.capabilities, hasReasoningLevels: true },
  };
};

describe('Chat', () => {
  beforeEach(() => {
    chatCallbacks.length = 0;
    listProfilesMock.mockReset();
    loadAppSettingsMock.mockReset();
    resumeChatMock.mockReset();
    sendChatMock.mockReset();
    cancelChatMock.mockReset();
    listConversationsMock.mockReset();
    createConversationMock.mockReset();
    getContextUsageMock.mockReset();
    saveProfileMock.mockReset();
    saveProfileMock.mockResolvedValue(undefined);

    listProfilesMock.mockResolvedValue([profile('p1')]);
    loadAppSettingsMock.mockResolvedValue({ selectedProviderId: 'p1' });
    resumeChatMock.mockResolvedValue([]);
    sendChatMock.mockResolvedValue(1);
    cancelChatMock.mockResolvedValue(undefined);
    listConversationsMock.mockResolvedValue([{ id: 'c1', title: 'Conversation', createdAt: 0 }]);
    createConversationMock.mockResolvedValue({ id: 'c2', title: 'Conversation', createdAt: 1 });
    getContextUsageMock.mockResolvedValue({ estimate: 120, inputBudget: 1000, window: 2048 });
  });

  it('loads profiles and resumes the conversation on mount', async () => {
    resumeChatMock.mockResolvedValue([item(1, 1, 'assistant_message', 'hello')]);

    render(<Chat />);

    await waitFor(() => {
      expect(listProfilesMock).toHaveBeenCalledTimes(1);
      expect(resumeChatMock).toHaveBeenCalledWith('c1');
    });

    await waitFor(() => {
      expect(screen.getByText('hello')).toBeInTheDocument();
    });
  });

  it('resumes user and assistant turns in order', async () => {
    resumeChatMock.mockResolvedValue([
      item(1, 1, 'user_message', 'question one'),
      item(2, 1, 'usage_report', '{}'),
      item(3, 1, 'assistant_message', 'answer one'),
    ]);

    render(<Chat />);

    await waitFor(() => {
      expect(screen.getByText('question one')).toBeInTheDocument();
      expect(screen.getByText('answer one')).toBeInTheDocument();
    });
    const items = screen.getAllByRole('listitem').map((li) => li.textContent ?? '');
    expect(items.findIndex((t) => t.includes('question one'))).toBeLessThan(
      items.findIndex((t) => t.includes('answer one')),
    );
  });

  it('streams assistant content from chat-event payloads', async () => {
    render(<Chat />);

    await waitFor(() => {
      expect(chatCallbacks.length).toBeGreaterThan(0);
    });
    await startTurn();

    const payload = {
      entryId: 1,
      message: { role: 'assistant', content: 'streamed' },
      toolCalls: [],
      usage: { prompt_tokens: 4, completion_tokens: 6, total_tokens: 10 },
    };

    await act(async () => {
      chatCallbacks[0]({ payload });
    });

    await waitFor(() => {
      expect(screen.getByText('streamed')).toBeInTheDocument();
    });
  });

  it('sends a message and receives a queue entry id', async () => {
    render(<Chat />);

    await waitFor(() => {
      expect(screen.getByLabelText('provider profile')).toBeInTheDocument();
    });

    fireEvent.change(screen.getByLabelText('chat message'), {
      target: { value: 'hi there' },
    });
    fireEvent.submit(screen.getByRole('button', { name: 'Send' }));

    await waitFor(() => {
      expect(sendChatMock).toHaveBeenCalledWith('p1', 'c1', 'hi there');
    });
  });

  it('cancels an in-flight chat', async () => {
    sendChatMock.mockResolvedValue(7);
    render(<Chat />);

    await waitFor(() => {
      expect(screen.getByLabelText('provider profile')).toBeInTheDocument();
    });

    fireEvent.change(screen.getByLabelText('chat message'), {
      target: { value: 'cancel me' },
    });

    // The first submit starts the stream; once streaming, the button becomes Cancel.
    fireEvent.submit(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() => {
      expect(sendChatMock).toHaveBeenCalledTimes(1);
    });
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));

    await waitFor(() => {
      expect(cancelChatMock).toHaveBeenCalledWith(7);
    });
  });

  it('renders markdown in assistant replies', async () => {
    render(<Chat />);
    await waitFor(() => expect(chatCallbacks.length).toBeGreaterThan(0));
    await startTurn();

    await act(async () => {
      chatCallbacks[0]({
        payload: {
          entryId: 1,
          message: { role: 'assistant', content: '**bold** and `code`\n\n- one\n- two' },
          usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 },
        },
      });
    });

    await waitFor(() => {
      expect(screen.getByText('bold').tagName).toBe('STRONG');
    });
    expect((await screen.findByText('code')).tagName).toBe('CODE');
    expect(screen.getAllByRole('listitem').some((li) => li.tagName === 'LI')).toBe(true);
  });

  it('does not load images or render raw HTML from a reply', async () => {
    render(<Chat />);
    await waitFor(() => expect(chatCallbacks.length).toBeGreaterThan(0));
    await startTurn();

    await act(async () => {
      chatCallbacks[0]({
        payload: {
          entryId: 1,
          message: {
            role: 'assistant',
            content: '![pic](https://example.com/x.png) <script>alert(1)</script>',
          },
          usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 },
        },
      });
    });

    await waitFor(() => expect(screen.getByText(/\[image: pic\]/)).toBeInTheDocument());
    expect(document.querySelector('img')).toBeNull();
    expect(document.querySelector('script')).toBeNull();
  });

  it('shows reasoning in a collapsed thought block', async () => {
    render(<Chat />);
    await waitFor(() => expect(chatCallbacks.length).toBeGreaterThan(0));
    await startTurn();

    await act(async () => {
      chatCallbacks[0]({
        payload: {
          entryId: 1,
          message: { role: 'assistant', content: 'final answer' },
          reasoning: 'secret plan',
          usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 },
        },
      });
    });

    await waitFor(() => expect(screen.getByText('secret plan')).toBeInTheDocument());
    const details = document.querySelector('details.chat__thought') as HTMLDetailsElement;
    expect(details).not.toBeNull();
    expect(details.open).toBe(false);
    expect(screen.getByText('Thought')).toBeInTheDocument();
  });

  it('restores persisted reasoning on resume', async () => {
    resumeChatMock.mockResolvedValue([
      item(1, 1, 'user_message', 'q'),
      item(2, 1, 'reasoning', 'earlier thoughts'),
      item(3, 1, 'assistant_message', 'answer'),
    ]);
    render(<Chat />);
    await waitFor(() => expect(screen.getByText('earlier thoughts')).toBeInTheDocument());
  });

  it('shows "User cancelled." and drops the cursor when a turn is cancelled', async () => {
    sendChatMock.mockResolvedValue(7);
    render(<Chat />);
    await waitFor(() => expect(screen.getByLabelText('provider profile')).toBeInTheDocument());

    fireEvent.change(screen.getByLabelText('chat message'), { target: { value: 'cancel me' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() => expect(sendChatMock).toHaveBeenCalledTimes(1));
    // Until the reply starts, the line under it says so (D-053).
    expect(screen.getByText('Waiting for the reply…')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(cancelChatMock).toHaveBeenCalledWith(7));

    // The core answers a cancel with a terminal event for the same entry.
    await act(async () => {
      terminalCallbacks['chat-cancelled']({ payload: { entryId: 7 } });
    });

    await waitFor(() => expect(screen.getByText('User cancelled.')).toBeInTheDocument());
    expect(document.querySelector('.chat__live')).toBeNull();
    expect(screen.getByRole('button', { name: 'Send' })).toBeInTheDocument();
  });

  it('starts the first conversation when none exists', async () => {
    listConversationsMock.mockResolvedValue([]);
    render(<Chat />);
    await waitFor(() => expect(createConversationMock).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(resumeChatMock).toHaveBeenCalledWith('c2'));
  });

  it('shows the core estimate against the input budget', async () => {
    render(<Chat />);
    await waitFor(() => expect(screen.getByText(/~120 of 1,000 input tokens/)).toBeInTheDocument());
    expect(getContextUsageMock).toHaveBeenCalledWith('p1', 'c1');
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '12');
    // The meter says the state in words (D-053).
    expect(screen.getByText('Room for about 880 more tokens')).toBeInTheDocument();
    expect(screen.getByText('Plenty of room')).toBeInTheDocument();
  });

  it('sends with Enter, adds a line with Shift+Enter, and keeps Send off while empty', async () => {
    render(<Chat />);
    await waitFor(() => expect(screen.getByLabelText('provider profile')).toBeInTheDocument());
    expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled();

    const box = screen.getByLabelText('chat message');
    fireEvent.change(box, { target: { value: 'two\nlines' } });
    expect(screen.getByRole('button', { name: 'Send' })).toBeEnabled();
    fireEvent.keyDown(box, { key: 'Enter', shiftKey: true });
    expect(sendChatMock).not.toHaveBeenCalled();

    fireEvent.keyDown(box, { key: 'Enter' });
    await waitFor(() => expect(sendChatMock).toHaveBeenCalledWith('p1', 'c1', 'two\nlines'));
  });

  it('returns a refused message to the input box', async () => {
    sendChatMock.mockResolvedValue(9);
    render(<Chat />);
    await waitFor(() => expect(screen.getByLabelText('provider profile')).toBeInTheDocument());
    fireEvent.change(screen.getByLabelText('chat message'), { target: { value: 'too long' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() => expect(sendChatMock).toHaveBeenCalledTimes(1));

    await act(async () => {
      terminalCallbacks['chat-error']({
        payload: { entryId: 9, kind: 'guard', error: 'Not sent: too many tokens' },
      });
    });

    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('Not sent'));
    expect(screen.getByLabelText('chat message')).toHaveValue('too long');
    expect(screen.queryByText('too long', { selector: '.chat__bubble' })).toBeNull();
  });

  it('handles a refusal that arrives before sendChat returns its entry id', async () => {
    // The core can refuse and emit chat-error before the IPC promise resolves.
    let resolveSend: (id: number) => void = () => {};
    sendChatMock.mockImplementation(
      () =>
        new Promise<number>((resolve) => {
          resolveSend = resolve;
        }),
    );
    render(<Chat />);
    await waitFor(() => expect(screen.getByLabelText('provider profile')).toBeInTheDocument());
    fireEvent.change(screen.getByLabelText('chat message'), { target: { value: 'too long' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() => expect(sendChatMock).toHaveBeenCalledTimes(1));

    await act(async () => {
      terminalCallbacks['chat-error']({
        payload: { entryId: 11, kind: 'guard', error: 'Not sent: too many tokens' },
      });
    });
    await act(async () => {
      resolveSend(11);
    });

    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('Not sent'));
    expect(screen.getByLabelText('chat message')).toHaveValue('too long');
    expect(screen.getByRole('button', { name: 'Send' })).toBeInTheDocument();
  });

  it('ignores early terminal events for other turns', async () => {
    let resolveSend: (id: number) => void = () => {};
    sendChatMock.mockImplementation(
      () =>
        new Promise<number>((resolve) => {
          resolveSend = resolve;
        }),
    );
    render(<Chat />);
    await waitFor(() => expect(screen.getByLabelText('provider profile')).toBeInTheDocument());
    fireEvent.change(screen.getByLabelText('chat message'), { target: { value: 'hello' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() => expect(sendChatMock).toHaveBeenCalledTimes(1));

    await act(async () => {
      terminalCallbacks['chat-error']({
        payload: { entryId: 3, kind: 'provider', error: 'old turn failed' },
      });
    });
    await act(async () => {
      resolveSend(12);
    });

    expect(screen.queryByRole('alert')).toBeNull();
    expect(screen.getByRole('button', { name: 'Cancel' })).toBeInTheDocument();
  });

  it('changes the reasoning level from the chat page', async () => {
    render(<Chat />);
    const select = await screen.findByLabelText('reasoning level');
    await waitFor(() => expect(select).toHaveValue('medium'));
    getContextUsageMock.mockResolvedValue({ estimate: 120, inputBudget: 800, window: 2048 });

    fireEvent.change(select, { target: { value: 'high' } });

    await waitFor(() => expect(saveProfileMock).toHaveBeenCalledTimes(1));
    const [saved] = saveProfileMock.mock.calls[0] as [Profile];
    expect(saved.id).toBe('p1');
    expect(saved.model.reasoningLevel).toBe('high');
    expect(saved.model.modelId).toBe('gpt-4o');
    // The budget changed, so the meter is refreshed.
    await waitFor(() => expect(screen.getByText(/~120 of 800 input tokens/)).toBeInTheDocument());
    expect(select).toHaveValue('high');
  });

  it('restores the reasoning level if saving fails', async () => {
    saveProfileMock.mockRejectedValue(new Error('disk full'));
    render(<Chat />);
    const select = await screen.findByLabelText('reasoning level');
    await waitFor(() => expect(select).toHaveValue('medium'));
    fireEvent.change(select, { target: { value: 'low' } });
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('disk full'));
    expect(select).toHaveValue('medium');
  });

  it('switches thinking off and on with the lightbulb', async () => {
    render(<Chat />);
    const bulb = await screen.findByRole('button', { name: 'Thinking' });
    await waitFor(() => expect(bulb).toHaveAttribute('aria-pressed', 'true'));
    expect(bulb).toHaveClass('chat__thinking--on');
    const select = screen.getByLabelText('reasoning level');
    expect(select).not.toBeDisabled();
    expect(screen.queryByRole('option', { name: /^Off/ })).toBeNull();

    fireEvent.click(bulb);
    await waitFor(() => expect(saveProfileMock).toHaveBeenCalledTimes(1));
    const [off] = saveProfileMock.mock.calls[0] as [Profile];
    expect(off.model.thinkingEnabled).toBe(false);
    expect(off.model.reasoningLevel).toBe('medium');
    await waitFor(() => expect(bulb).toHaveAttribute('aria-pressed', 'false'));
    expect(bulb).not.toHaveClass('chat__thinking--on');
    expect(select).toBeDisabled();

    fireEvent.click(bulb);
    await waitFor(() => expect(saveProfileMock).toHaveBeenCalledTimes(2));
    const [on] = saveProfileMock.mock.calls[1] as [Profile];
    expect(on.model.thinkingEnabled).toBe(true);
    await waitFor(() => expect(bulb).toHaveAttribute('aria-pressed', 'true'));
  });

  it('hides the reasoning selector for models without reasoning levels', async () => {
    const plain = profile('p1');
    plain.capabilities.hasReasoningLevels = false;
    listProfilesMock.mockResolvedValue([plain]);
    render(<Chat />);
    await screen.findByRole('button', { name: 'Thinking' });
    expect(screen.queryByLabelText('reasoning level')).toBeNull();
  });

  it('hides both thinking controls for a model known not to think', async () => {
    const noThink = profile('p1');
    noThink.capabilities.canThink = false;
    listProfilesMock.mockResolvedValue([noThink]);
    render(<Chat />);
    await waitFor(() => expect(getContextUsageMock).toHaveBeenCalled());
    expect(screen.queryByRole('button', { name: 'Thinking' })).toBeNull();
    expect(screen.queryByLabelText('reasoning level')).toBeNull();
  });

  it('picks up a profile updated by thinking detection', async () => {
    const plain = profile('p1');
    plain.capabilities.hasReasoningLevels = false;
    plain.capabilities.canThink = false;
    listProfilesMock.mockResolvedValue([plain]);
    render(<Chat />);
    await waitFor(() => expect(terminalCallbacks['profile-updated']).toBeDefined());
    expect(screen.queryByRole('button', { name: 'Thinking' })).toBeNull();

    await act(async () => {
      terminalCallbacks['profile-updated']({
        payload: {
          ...plain,
          capabilities: { ...plain.capabilities, canThink: true, canThinkSource: 'discovered' },
        },
      });
    });
    expect(screen.getByRole('button', { name: 'Thinking' })).toBeInTheDocument();
  });

  it('copies a reply as raw markdown', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    const markdown = '# Title\n\n**bold** and `code`\n\n- one';
    resumeChatMock.mockResolvedValue([
      item(1, 1, 'user_message', 'question'),
      item(2, 1, 'reasoning', 'private thoughts'),
      item(3, 1, 'assistant_message', markdown),
    ]);
    render(<Chat />);

    const copy = await screen.findByRole('button', { name: 'Copy' });
    expect(screen.getAllByRole('button', { name: 'Copy' })).toHaveLength(1);
    fireEvent.click(copy);

    await waitFor(() => expect(writeText).toHaveBeenCalledWith(markdown));
    expect(await screen.findByRole('button', { name: 'Copied' })).toBeInTheDocument();
  });

  it('shows no copy button on a reply that is still streaming', async () => {
    sendChatMock.mockResolvedValue(5);
    render(<Chat />);
    await waitFor(() => expect(screen.getByLabelText('provider profile')).toBeInTheDocument());
    fireEvent.change(screen.getByLabelText('chat message'), { target: { value: 'hi' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() => expect(sendChatMock).toHaveBeenCalled());
    await act(async () => {
      chatCallbacks[0]({
        payload: {
          entryId: 5,
          message: { role: 'assistant', content: 'partial' },
          usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 },
        },
      });
    });
    expect(screen.queryByRole('button', { name: 'Copy' })).toBeNull();

    await act(async () => {
      terminalCallbacks['chat-complete']({
        payload: {
          entryId: 5,
          usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 },
          context: { estimate: 10, inputBudget: 1000, window: 2048 },
        },
      });
    });
    expect(await screen.findByRole('button', { name: 'Copy' })).toBeInTheDocument();
  });

  it('ignores reply snapshots from a turn that is not the active one', async () => {
    render(<Chat />);
    await startTurn();
    await act(async () => {
      chatCallbacks[0]({
        payload: {
          entryId: 99,
          message: { role: 'assistant', content: 'from another turn' },
          usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 },
        },
      });
    });
    expect(screen.queryByText('from another turn')).toBeNull();
  });

  it('sends a queued message once the active turn completes', async () => {
    sendChatMock.mockResolvedValueOnce(1).mockResolvedValueOnce(2);
    render(<Chat />);
    await startTurn();
    // While a reply streams, the box stays editable and Enter queues the
    // message (there is no Send button; Codex review on PR 8).
    const box = screen.getByLabelText('chat message');
    expect(box).toBeEnabled();
    fireEvent.change(box, { target: { value: 'next one' } });
    fireEvent.keyDown(box, { key: 'Enter' });
    expect(await screen.findByText('next one')).toBeInTheDocument();
    expect(sendChatMock).toHaveBeenCalledTimes(1);

    await act(async () => {
      terminalCallbacks['chat-complete']({
        payload: {
          entryId: 1,
          usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 },
          context: { estimate: 10, inputBudget: 1000, window: 2048 },
        },
      });
    });
    await waitFor(() => expect(sendChatMock).toHaveBeenLastCalledWith('p1', 'c1', 'next one'));
    expect(sendChatMock).toHaveBeenCalledTimes(2);
  });

  it('"Send now" stops the streaming reply, then sends the queued message', async () => {
    sendChatMock.mockResolvedValueOnce(1).mockResolvedValueOnce(2);
    render(<Chat />);
    await startTurn();
    // While a reply streams, Enter queues the message (there is no Send button).
    fireEvent.change(screen.getByLabelText('chat message'), { target: { value: 'steer' } });
    fireEvent.submit(screen.getByLabelText('chat message').closest('form') as HTMLFormElement);
    fireEvent.click(await screen.findByRole('button', { name: 'Send queued message now' }));

    await waitFor(() => expect(cancelChatMock).toHaveBeenCalledWith(1));
    expect(sendChatMock).toHaveBeenCalledTimes(1);
    await act(async () => {
      terminalCallbacks['chat-cancelled']({ payload: { entryId: 1 } });
    });
    await waitFor(() => expect(sendChatMock).toHaveBeenLastCalledWith('p1', 'c1', 'steer'));
  });

  it('keeps a queued message when the active turn fails', async () => {
    render(<Chat />);
    await startTurn();
    // While a reply streams, Enter queues the message (there is no Send button).
    fireEvent.change(screen.getByLabelText('chat message'), { target: { value: 'later' } });
    fireEvent.submit(screen.getByLabelText('chat message').closest('form') as HTMLFormElement);
    await act(async () => {
      terminalCallbacks['chat-error']({
        payload: { entryId: 1, kind: 'provider', error: 'server down' },
      });
    });
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(sendChatMock).toHaveBeenCalledTimes(1);
    expect(screen.getByText('later')).toBeInTheDocument();
  });

  it('shows endpoint warnings', async () => {
    render(<Chat />);
    await waitFor(() => expect(terminalCallbacks['chat-warning']).toBeDefined());
    await act(async () => {
      terminalCallbacks['chat-warning']({
        payload: { entryId: 1, warning: { kind: 'no_usage' }, message: 'No usage reported.' },
      });
    });
    expect(screen.getByText('No usage reported.')).toBeInTheDocument();
  });

  it('marks a compaction before the turn it made room for', async () => {
    render(<Chat />);
    await startTurn();
    await waitFor(() => expect(terminalCallbacks['chat-compacted']).toBeDefined());
    await act(async () => {
      terminalCallbacks['chat-compacted']({
        payload: { entryId: 1, replaced: 12, fallback: false, summaryTokens: 300 },
      });
    });
    const note = screen.getByText(/Context compacted: 12 earlier items were summarized/);
    expect(note).toBeInTheDocument();
    expect(note.closest('li')).toHaveAttribute('role', 'status');
    // The note sits before the user's pending message.
    const items = Array.from(document.querySelectorAll('li.chat__message'));
    const noteAt = items.findIndex((li) => li.textContent?.startsWith('Context compacted'));
    const userAt = items.findIndex((li) => li.textContent === 'hi');
    expect(noteAt).toBeGreaterThanOrEqual(0);
    expect(noteAt).toBeLessThan(userAt);
  });

  it('ignores a compaction from another turn', async () => {
    render(<Chat />);
    await startTurn();
    await waitFor(() => expect(terminalCallbacks['chat-compacted']).toBeDefined());
    await act(async () => {
      terminalCallbacks['chat-compacted']({
        payload: { entryId: 99, replaced: 3, fallback: false, summaryTokens: 10 },
      });
    });
    expect(screen.queryByText(/Context compacted/)).not.toBeInTheDocument();
  });

  it('shows a marker for each summary in resumed history', async () => {
    resumeChatMock.mockResolvedValue([
      item(1, 1, 'user_message', 'first'),
      item(2, 1, 'assistant_message', 'answer'),
      { ...item(3, 2, 'summary', '[Context summary: ...]'), refs: ['itm_1', 'itm_2'] },
      item(4, 2, 'user_message', 'second'),
    ]);
    render(<Chat />);
    expect(
      await screen.findByText(/Context compacted: 2 earlier items were summarized/),
    ).toBeInTheDocument();
    // The digest itself is not shown as a message.
    expect(screen.queryByText('[Context summary: ...]')).not.toBeInTheDocument();
  });

  it('starts a new conversation on request', async () => {
    render(<Chat />);
    await waitFor(() => expect(resumeChatMock).toHaveBeenCalledWith('c1'));
    fireEvent.click(screen.getByRole('button', { name: 'New conversation' }));
    await waitFor(() => expect(createConversationMock).toHaveBeenCalledTimes(1));
    fireEvent.change(screen.getByLabelText('chat message'), { target: { value: 'fresh' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() => expect(sendChatMock).toHaveBeenCalledWith('p1', 'c2', 'fresh'));
  });
});
