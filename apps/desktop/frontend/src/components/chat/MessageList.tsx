import { Fragment, type RefObject } from 'react';
import type { ChatMessage } from '../../settings';
import CopyButton from './CopyButton';
import SafeMarkdown from './SafeMarkdown';
import ToolCalls from './ToolCalls';
import Typewriter, { LiveLine } from './Typewriter';

interface MessageListProps {
  messages: ChatMessage[];
  streaming: boolean;
  /** Index of the reply streamed in this session; only it is typed out. */
  liveIndex: number | null;
  /** A "User cancelled." note is drawn after this many messages. */
  cancelledAfter: number | null;
  queuedMessage: string | null;
  onSendNow: () => void;
  listRef: RefObject<HTMLOListElement>;
  onScroll: (el: HTMLOListElement) => void;
  onProgress: () => void;
}

/** The conversation: your messages, replies with their thinking, and notes. */
function MessageList({
  messages,
  streaming,
  liveIndex,
  cancelledAfter,
  queuedMessage,
  onSendNow,
  listRef,
  onScroll,
  onProgress,
}: MessageListProps): JSX.Element {
  const lastIndex = messages.length - 1;

  return (
    <ol className="chat__messages" ref={listRef} onScroll={(e) => onScroll(e.currentTarget)}>
      {messages.map((message, index) => {
        const inFlight = streaming && index === lastIndex;
        return (
          <Fragment key={`${message.role}-${index}`}>
            {message.role === 'note' ? (
              <li className="chat__message chat__note chat__note--compacted" role="status">
                {message.content}
              </li>
            ) : message.role === 'user' ? (
              <li className="chat__message chat__message--user">
                <div className="chat__bubble">{message.content}</div>
              </li>
            ) : (
              <li className={`chat__message chat__message--${message.role}`}>
                {message.reasoning ? (
                  <details className="chat__thought">
                    <summary>{inFlight && !message.content ? 'Thinking…' : 'Thought'}</summary>
                    <div className="chat__thought__body">{message.reasoning}</div>
                  </details>
                ) : null}
                <div className="chat__reply">
                  {index === liveIndex ? (
                    <Typewriter
                      text={message.content}
                      streaming={streaming}
                      liveLabel={message.content ? 'Writing…' : null}
                      onProgress={onProgress}
                    />
                  ) : (
                    <SafeMarkdown text={message.content} />
                  )}
                </div>
                {message.tools && message.tools.length > 0 && <ToolCalls tools={message.tools} />}
                {message.content !== '' && !inFlight && <CopyButton text={message.content} />}
              </li>
            )}
            {cancelledAfter === index + 1 && (
              <li className="chat__message chat__note" role="status">
                User cancelled.
              </li>
            )}
          </Fragment>
        );
      })}
      {streaming && messages[lastIndex]?.role !== 'assistant' && (
        <li className="chat__message chat__message--assistant chat__message--streaming">
          <LiveLine label="Waiting for the reply…" />
        </li>
      )}
      {queuedMessage !== null && (
        <li className="chat__message chat__message--queued" aria-live="polite">
          <div className="chat__message__role">Queued</div>
          <div className="chat__message__content">
            {queuedMessage}
            <button
              type="button"
              className="button button--small"
              onClick={onSendNow}
              aria-label="Send queued message now"
            >
              Send now
            </button>
          </div>
        </li>
      )}
    </ol>
  );
}

export default MessageList;
