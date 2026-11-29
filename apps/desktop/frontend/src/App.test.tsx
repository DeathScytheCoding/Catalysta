import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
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

    await waitFor(() => {
      expect(screen.getByText('#1 record — {"text":"hello"}')).toBeInTheDocument();
    });
  });
});
