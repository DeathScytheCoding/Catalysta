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
    // The provider settings screen maps over the profile list, so it needs an array.
    invokeMock.mockImplementation(async (command) => (command === 'profiles_list' ? [] : 1));
  });

  const flushEvent = async () => {
    // Invoke the callback the event log registered via listen(), then settle state.
    const call = listenMock.mock.calls.find(([name]) => name === 'demo-event');
    if (!call) {
      throw new Error('the event log did not listen for demo-event');
    }
    const cb = call[1] as unknown as (event: {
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

  it('opens Chat first and switches screens from the rail', () => {
    render(<App />);
    const rail = screen.getByRole('navigation', { name: 'Sections' });
    expect(screen.getByRole('button', { name: 'Chat' })).toHaveAttribute('aria-current', 'page');
    expect(screen.getByRole('heading', { name: 'Chat' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Providers' }));
    expect(screen.getByRole('heading', { name: 'Provider settings' })).toBeInTheDocument();
    expect(rail).toContainElement(screen.getByRole('button', { name: /Event log/ }));
  });

  it('records a note and shows the emitted event', async () => {
    render(<App />);
    // The event log is a development-only screen (D-051); tests run as development.
    fireEvent.click(screen.getByRole('button', { name: /Event log/ }));
    const input = screen.getByLabelText('note text') as HTMLInputElement;
    fireEvent.change(input, { target: { value: 'hello' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Record' }));

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('record', { text: 'hello' });
    });

    await flushEvent();

    await waitFor(() => {
      expect(screen.getByText('#1 record — {"text":"hello"}')).toBeInTheDocument();
    });
  });
});
