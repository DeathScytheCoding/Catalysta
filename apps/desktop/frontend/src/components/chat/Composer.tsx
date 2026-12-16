import { useLayoutEffect, useRef, type ReactNode } from 'react';
import { SendIcon, StopIcon } from '../icons';

/** The box grows up to this share of the chat's height, then scrolls (D-053). */
const MAX_SHARE = 0.4;
const MIN_MAX_HEIGHT = 120;

interface ComposerProps {
  value: string;
  streaming: boolean;
  onChange: (value: string) => void;
  onSubmit: () => void;
  onCancel: () => void;
  /** Drawn on the box's top edge: the context meter's line. */
  meter?: ReactNode;
}

/**
 * The message box (Tidewater, D-053). It grows with its text before it scrolls,
 * Enter sends and Shift+Enter adds a line, and Send and Cancel are bare icons
 * in one place: an up arrow when idle, a stop square while a reply streams.
 * The box stays editable while a reply streams: Enter then queues the message
 * as a steering message (S3-07), sent after the reply or with "Send now".
 */
function Composer({
  value,
  streaming,
  onChange,
  onSubmit,
  onCancel,
  meter,
}: ComposerProps): JSX.Element {
  const boxRef = useRef<HTMLTextAreaElement | null>(null);

  useLayoutEffect(() => {
    const box = boxRef.current;
    if (!box) {
      return;
    }
    const fit = () => {
      const chat = box.closest('.chat');
      const room = chat ? chat.clientHeight : window.innerHeight;
      const max = Math.max(MIN_MAX_HEIGHT, room * MAX_SHARE);
      box.style.height = 'auto';
      const wanted = box.scrollHeight;
      box.style.height = `${Math.min(wanted, max)}px`;
      box.style.overflowY = wanted > max ? 'auto' : 'hidden';
    };
    fit();
    window.addEventListener('resize', fit);
    return () => window.removeEventListener('resize', fit);
  }, [value]);

  return (
    <form
      className="chat__composer"
      onSubmit={(e) => {
        e.preventDefault();
        onSubmit();
      }}
    >
      {meter}
      <textarea
        ref={boxRef}
        rows={1}
        aria-label="chat message"
        value={value}
        placeholder="Type a message. Shift+Enter adds a line."
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault();
            e.currentTarget.form?.requestSubmit();
          }
        }}
      />
      {streaming ? (
        <button
          type="button"
          className="chat__composer-icon chat__composer-icon--cancel"
          aria-label="Cancel"
          title="Cancel the reply"
          onClick={onCancel}
        >
          <StopIcon size={28} />
        </button>
      ) : (
        <button
          type="submit"
          className="chat__composer-icon"
          aria-label="Send"
          title="Send (Enter)"
          disabled={value.trim() === ''}
        >
          <SendIcon size={22} />
        </button>
      )}
    </form>
  );
}

export default Composer;
