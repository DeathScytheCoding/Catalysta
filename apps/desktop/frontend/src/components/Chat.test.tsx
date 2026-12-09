import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor, act } from '@testing-library/react';
import Chat from './Chat';
import type { Profile } from './Chat';

const listProfilesMock = vi.fn();
const loadAppSettingsMock = vi.fn();
const resumeChatMock = vi.fn();
const startChatMock = vi.fn();
const cancelChatMock = vi.fn();

// Module mock of the settings API so the chat component can be exercised in
// jsdom without a Tauri backend. This mirrors the ProviderSettings.test.tsx
// approach and covers the new chat IPC functions.
vi.mock('../settings', () => ({
  listProfiles: (...args: unknown[]) => listProfilesMock(...args),
  loadAppSettings: (...args: unknown[]) => loadAppSettingsMock(...args),
  resumeChat: (...args: unknown[]) => resumeChatMock(...args),
  startChat: (...args: unknown[]) => startChatMock(...args),
  cancelChat: (...args: unknown[]) => cancelChatMock(...args),
}));

// Capture the chat-event listener callbacks so a test can drive a payload.
const chatCallbacks: Array<(event: { payload: unknown }) => void> = [];

vi.mock('@tauri-apps/api/event', () => ({
  listen: (name: string, cb: (event: { payload: unknown }) => void) => {
    if (name === 'chat-event') {
      chatCallbacks.push(cb);
    }
    return Promise.resolve(vi.fn());
  },
}));

const profile = (id: string): Profile => ({
  id,
  name: `Profile ${id}`,
  model: { modelId: 'gpt-4o', contextWindow: 1000 },
});

describe('Chat', () => {
  beforeEach(() => {
    chatCallbacks.length = 0;
    listProfilesMock.mockReset();
    loadAppSettingsMock.mockReset();
    resumeChatMock.mockReset();
    startChatMock.mockReset();
    cancelChatMock.mockReset();

    listProfilesMock.mockResolvedValue([profile('p1')]);
    loadAppSettingsMock.mockResolvedValue({ selectedProviderId: 'p1' });
    resumeChatMock.mockResolvedValue([]);
    startChatMock.mockResolvedValue(1);
    cancelChatMock.mockResolvedValue(undefined);
  });

  it('loads profiles and resumes the conversation on mount', async () => {
    resumeChatMock.mockResolvedValue([
      { id: 1, kind: 'assistant', payload: { role: 'assistant', content: 'hello' }, createdAt: 0 },
    ]);

    render(<Chat />);

    await waitFor(() => {
      expect(listProfilesMock).toHaveBeenCalledTimes(1);
      expect(resumeChatMock).toHaveBeenCalledTimes(1);
    });

    await waitFor(() => {
      expect(screen.getByText('hello')).toBeInTheDocument();
    });
  });

  it('resumes user and assistant turns in order', async () => {
    resumeChatMock.mockResolvedValue([
      { id: 1, kind: 'user', payload: { role: 'user', content: 'question one' }, createdAt: 0 },
      {
        id: 2,
        kind: 'assistant',
        payload: { role: 'assistant', content: 'answer one' },
        createdAt: 1,
      },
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

    const payload = {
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
    fireEvent.submit(screen.getByRole('button'));

    await waitFor(() => {
      expect(startChatMock).toHaveBeenCalledWith('p1', [{ role: 'user', content: 'hi there' }]);
    });
  });

  it('cancels an in-flight chat', async () => {
    startChatMock.mockResolvedValue(7);
    render(<Chat />);

    await waitFor(() => {
      expect(screen.getByLabelText('provider profile')).toBeInTheDocument();
    });

    fireEvent.change(screen.getByLabelText('chat message'), {
      target: { value: 'cancel me' },
    });

    // The first submit starts the stream; once streaming, the button becomes Cancel.
    fireEvent.submit(screen.getByRole('button'));
    await waitFor(() => {
      expect(startChatMock).toHaveBeenCalledTimes(1);
    });
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));

    await waitFor(() => {
      expect(cancelChatMock).toHaveBeenCalledWith(7);
    });
  });
});
