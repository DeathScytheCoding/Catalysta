import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import SafeMarkdown from './SafeMarkdown';
import ToolCalls from './ToolCalls';
import { revealHidden } from './unicode';

const openLinkMock = vi.fn();

vi.mock('../../settings', async () => {
  const actual = await vi.importActual<typeof import('../../settings')>('../../settings');
  return { ...actual, openLink: (...args: unknown[]) => openLinkMock(...args) };
});

describe('safe rendering (PI-8, PB-053)', () => {
  beforeEach(() => {
    openLinkMock.mockReset();
    openLinkMock.mockResolvedValue(undefined);
  });

  it('flags bidi overrides, zero-width, and tag characters', () => {
    const { text, hidden } = revealHidden('a\u202Eb\u200Bc\u{E0041}d');
    expect(hidden).toBe(3);
    expect(text).toBe('a⟦U+202E⟧b⟦U+200B⟧c⟦U+E0041⟧d');
    expect(revealHidden('plain text, é and 漢字').hidden).toBe(0);
  });

  it('shows hidden characters in a reply and says so', () => {
    render(<SafeMarkdown text={'Run evil\u202Etxt.exe now'} />);
    expect(screen.getByRole('note')).toHaveTextContent('1 hidden character');
    expect(screen.getByText(/evil⟦U\+202E⟧txt\.exe/)).toBeInTheDocument();
  });

  it('shows a link destination and opens it only after a confirm', async () => {
    render(<SafeMarkdown text="See [the docs](https://example.com/guide)." />);
    expect(screen.getByText('(https://example.com/guide)')).toBeInTheDocument();
    expect(document.querySelector('a')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'the docs' }));
    expect(openLinkMock).not.toHaveBeenCalled();
    expect(screen.getByRole('alertdialog')).toHaveTextContent('Open https://example.com/guide');
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(openLinkMock).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'the docs' }));
    fireEvent.click(screen.getByRole('button', { name: 'Open' }));
    expect(openLinkMock).toHaveBeenCalledWith('https://example.com/guide');
  });

  it('never makes a file or script link clickable', () => {
    render(<SafeMarkdown text="[run](file:///C:/calc.exe) and [x](javascript:alert(1))" />);
    expect(screen.queryByRole('button')).toBeNull();
    expect(screen.getByText('run')).toBeInTheDocument();
  });

  it('reports a link the core refuses', async () => {
    openLinkMock.mockRejectedValue('only http, https, and mailto links can be opened');
    render(<SafeMarkdown text="[site](https://example.com/)" />);
    fireEvent.click(screen.getByRole('button', { name: 'site' }));
    fireEvent.click(screen.getByRole('button', { name: 'Open' }));
    await waitFor(() =>
      expect(screen.getByRole('alert')).toHaveTextContent('only http, https, and mailto'),
    );
  });

  it('shows tool calls collapsed, with status and flagged output', () => {
    render(
      <ToolCalls
        tools={[
          {
            id: 'c1',
            name: 'read_file',
            args: '{"path":"src/lib.rs"}',
            result: 'fn main() {}\u200B',
            failed: false,
          },
          {
            id: 'c2',
            name: 'run_command',
            args: '{"command":"cargo test"}',
            result: 'exit code 101\nfailed',
            failed: true,
          },
          { id: 'c3', name: 'list_dir', args: '{}' },
        ]}
      />,
    );
    const details = document.querySelectorAll('details');
    expect(details).toHaveLength(3);
    details.forEach((d) => expect(d.open).toBe(false));
    expect(screen.getByText('src/lib.rs')).toBeInTheDocument();
    expect(screen.getByText('cargo test')).toBeInTheDocument();
    expect(screen.getByText('failed')).toBeInTheDocument();
    expect(screen.getByText('no result')).toBeInTheDocument();
    expect(screen.getByText(/fn main\(\) \{\}⟦U\+200B⟧/)).toBeInTheDocument();
    expect(screen.getByRole('note')).toHaveTextContent('1 hidden character');
  });
});
