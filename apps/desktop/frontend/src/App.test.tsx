import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor, act } from '@testing-library/react';
import App from './App';
import * as coreModule from '@tauri-apps/api/core';
import * as eventModule from '@tauri-apps/api/event';

const invokeMock = vi.mocked(coreModule.invoke);
const listenMock = vi.mocked(eventModule.listen);

describe('App', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    listenMock.mockReset();
    // listen resolves to the unlisten callback the component awaits on cleanup.
    listenMock.mockResolvedValue(vi.fn());
    invokeMock.mockResolvedValue(1);
  });

  const flushEvent = async () => {
    // Invoke the callback the app registered via listen(), then settle state.
    const cb = listenMock.mock.calls[0][1] as unknown as (event: {
      payload: { id: number; kind: string; payload: unknown; createdAt: number };
    }) => void;
    await act(async () => {
      cb({
        payload: { id: 1, kind: 'record', payload: { text: 'hello' }, createdAt: 0 },
      });
    });
  };

  it('renders the application marker', () => {
    render(<App />);
    expect(screen.getByText('Catalysta')).toBeInTheDocument();
  });

  it('records a note and shows the emitted event', async () => {
    render(<App />);
    const input = screen.getByLabelText('note text') as HTMLInputElement;
    fireEvent.change(input, { target: { value: 'hello' } });
    fireEvent.submit(screen.getByRole('button'));

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('record', { text: 'hello' });
    });

    await flushEvent();

    await waitFor(() => {
      expect(screen.getByText('#1 record — {"text":"hello"}')).toBeInTheDocument();
    });
  });
});
