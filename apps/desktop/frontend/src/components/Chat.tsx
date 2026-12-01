// Chat panel for the Catalysta sprint-3 demo.
//
// Pure view layer: it only talks to the Rust core through the chat command/
// event boundary defined in `apps/desktop/src-tauri/src/chat.rs`. All streaming,
// persistence, and queue logic live in the core; this component only renders
// streamed payloads and forwards user actions.
//
// Contract (see `docs/MASTER-SPEC.md` §3):
//   * `startChat(profileId, messages)` runs through the serialized request
//     pipeline (ARCH-7) and returns a queue entry id.
//   * `listen("chat-event", ...)` receives streamed `NormalizedResponse`
//     payloads with full accumulated content after each token batch.
//   * `listen("chat-complete", ...)` / `listen("chat-error", ...)` tell the UI
//     when the stream ends so it can finalize the last assistant message.
//   * `cancelChat(entryId)` flags the in-flight request so the stream stops.
//   * `resumeChat()` returns persisted events the UI reconstructs from.
import { useCallback, useEffect, useRef, useState } from 'react';
import { type Event, listen } from '@tauri-apps/api/event';
import './Chat.css';
import {
  type ChatCompletePayload,
  type ChatErrorPayload,
  type ChatEvent as PersistedChatEvent,
  type ChatEventPayload,
  type ChatMessage,
  type ChatUsage,
  cancelChat,
  listProfiles,
  loadAppSettings,
  resumeChat,
  startChat,
} from '../settings';

export interface Profile {
  id: string;
  name: string;
  model: { modelId: string; contextWindow: number | null };
}

type ChatStatus = 'idle' | 'streaming' | 'error';

/** Rebuild a conversation from persisted `kind === "assistant"` events. */
function reconstructMessages(events: PersistedChatEvent[]): ChatMessage[] {
  const messages: ChatMessage[] = [];
  for (const event of events) {
    if (event.kind !== 'assistant') {
      continue;
    }
    const role = (event.payload.role ?? 'assistant') as ChatMessage['role'];
    const content = (event.payload.content ?? '') as string;
    messages.push({ role, content });
  }
  return messages;
}

function formatUsage(usage: ChatUsage | null | undefined): string {
  const tokens = usage?.total_tokens ?? 0;
  const prompt = usage?.prompt_tokens ?? 0;
  const completion = usage?.completion_tokens ?? 0;
  return `${tokens} tokens · in ${prompt} / out ${completion}`;
}

function Chat(): JSX.Element {
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [input, setInput] = useState('');
  const [status, setStatus] = useState<ChatStatus>('idle');
  const [error, setError] = useState('');
  const [usage, setUsage] = useState<ChatUsage | null>(null);
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [selectedProfileId, setSelectedProfileId] = useState('');
  const [statusMsg, setStatusMsg] = useState('');

  // The queue entry id of the in-flight chat, so Cancel can target it.
  const entryIdRef = useRef<number | null>(null);

  // Mirror of `status` so the frozen listener callbacks below read the live
  // value instead of the one captured on the first render.
  const statusRef = useRef<ChatStatus>('idle');
  statusRef.current = status;

  // Load persisted profiles + selected provider, then resume the conversation.
  useEffect(() => {
    let unlistenChat: (() => void) | undefined;
    let unlistenComplete: (() => void) | undefined;
    let unlistenError: (() => void) | undefined;

    const load = async () => {
      setError('');
      setStatusMsg('Loading…');
      try {
        const [settings, list] = await Promise.all([loadAppSettings(), listProfiles()]);
        setProfiles(list);
        const selectedId = settings.selectedProviderId;
        setSelectedProfileId(
          selectedId && list.some((p) => p.id === selectedId) ? selectedId : (list[0]?.id ?? ''),
        );

        const resumed = await resumeChat();
        setMessages(reconstructMessages(resumed));
        setStatusMsg('');
      } catch (err) {
        setError(String(err instanceof Error ? err.message : err));
        setStatusMsg('');
      }
    };

    void load();

    // Streamed assistant content (full accumulated after each token batch).
    const onChat = (event: Event<ChatEventPayload>) => {
      const payload = event.payload;
      setUsage(payload.usage);
      setMessages((prev) => {
        const last = prev[prev.length - 1];
        if (last && last.role === 'assistant') {
          return [...prev.slice(0, -1), { role: 'assistant', content: payload.message.content }];
        }
        return [...prev, { role: 'assistant', content: payload.message.content }];
      });
    };

    // Terminal: stream finished successfully.
    const onComplete = (event: Event<ChatCompletePayload>) => {
      setUsage(event.payload.usage);
      entryIdRef.current = null;
      if (statusRef.current === 'streaming') {
        setStatus('idle');
      }
      setStatusMsg('');
    };

    // Terminal: stream failed or was cancelled.
    const onError = (event: Event<ChatErrorPayload>) => {
      entryIdRef.current = null;
      setStatus('error');
      setStatusMsg('');
      setError(event.payload.error || 'Streaming failed.');
    };

    const chatPromise = listen<ChatEventPayload>('chat-event', onChat);
    const completePromise = listen<ChatCompletePayload>('chat-complete', onComplete);
    const errorPromise = listen<ChatErrorPayload>('chat-error', onError);
    chatPromise.then((fn) => {
      unlistenChat = fn;
    });
    completePromise.then((fn) => {
      unlistenComplete = fn;
    });
    errorPromise.then((fn) => {
      unlistenError = fn;
    });

    return () => {
      void chatPromise;
      void completePromise;
      void errorPromise;
      if (unlistenChat) {
        void unlistenChat();
      }
      if (unlistenComplete) {
        void unlistenComplete();
      }
      if (unlistenError) {
        void unlistenError();
      }
    };
  }, []);

  const onSubmit = useCallback(async () => {
    const trimmed = input.trim();
    if (trimmed === '' || status === 'streaming') {
      return;
    }
    const profileId = selectedProfileId || profiles[0]?.id;
    if (!profileId) {
      setError('Select a provider profile first.');
      return;
    }
    setError('');
    setStatus('streaming');
    setStatusMsg('Streaming…');
    setInput('');

    const userMessage: ChatMessage = { role: 'user', content: trimmed };
    const history = [...messages, userMessage];
    setMessages(history);

    try {
      const entryId = await startChat(profileId, history);
      entryIdRef.current = entryId;
    } catch (err) {
      entryIdRef.current = null;
      setStatus('error');
      setStatusMsg('');
      setError(String(err instanceof Error ? err.message : err));
    }
  }, [input, status, selectedProfileId, profiles, messages]);

  const onCancel = useCallback(async () => {
    const entryId = entryIdRef.current;
    entryIdRef.current = null;
    if (entryId !== null) {
      setStatus('idle');
      setStatusMsg('Cancelled.');
      try {
        await cancelChat(entryId);
      } catch (err) {
        setError(String(err instanceof Error ? err.message : err));
      }
    }
  }, []);

  const selectedProfile = profiles.find((p) => p.id === selectedProfileId) ?? null;
  const contextWindow = selectedProfile?.model.contextWindow ?? null;
  const usagePercent =
    usage && contextWindow && contextWindow > 0
      ? Math.min(100, (usage.total_tokens / contextWindow) * 100)
      : 0;

  return (
    <section className="chat" aria-busy={status === 'streaming'}>
      <header className="chat__header">
        <h2>Chat</h2>
        <div className="chat__profile">
          <label htmlFor="chat-profile">Provider</label>
          <select
            id="chat-profile"
            aria-label="provider profile"
            value={selectedProfileId}
            onChange={(e) => setSelectedProfileId(e.target.value)}
            disabled={status === 'streaming'}
          >
            <option value="">Select a profile…</option>
            {profiles.map((profile) => (
              <option key={profile.id} value={profile.id}>
                {profile.name || profile.model.modelId}
              </option>
            ))}
          </select>
        </div>
      </header>

      {error !== '' && (
        <p className="status status--error" role="alert">
          {error}
        </p>
      )}
      {statusMsg !== '' && (
        <p className="status status--note" role="status">
          {statusMsg}
        </p>
      )}

      <ol className="chat__messages">
        {messages.map((message, index) => (
          <li
            key={`${message.role}-${index}`}
            className={`chat__message chat__message--${message.role}`}
          >
            <div className="chat__message__role">{message.role}</div>
            <div className="chat__message__content">{message.content}</div>
          </li>
        ))}
        {status === 'streaming' && (
          <li className="chat__message chat__message--assistant chat__message--streaming">
            <span className="chat__cursor">▍</span>
          </li>
        )}
      </ol>

      {usage && (
        <div className="chat__context" aria-label="context usage">
          <div
            className="chat__context__bar"
            role="progressbar"
            aria-valuenow={Math.round(usagePercent)}
            aria-valuemin={0}
            aria-valuemax={100}
          >
            <div className="chat__context__fill" style={{ width: `${usagePercent}%` }} />
          </div>
          <span className="chat__context__label">
            {formatUsage(usage)}
            {contextWindow ? ` · ${contextWindow} token window` : ''}
          </span>
        </div>
      )}

      <form
        className="chat__composer"
        onSubmit={(e) => {
          e.preventDefault();
          void onSubmit();
        }}
      >
        <input
          aria-label="chat message"
          value={input}
          placeholder="Type a message…"
          disabled={status === 'streaming'}
          onChange={(e) => setInput(e.target.value)}
        />
        {status === 'streaming' ? (
          <button type="button" className="button" onClick={onCancel}>
            Cancel
          </button>
        ) : (
          <button type="submit" disabled={input.trim() === ''}>
            Send
          </button>
        )}
      </form>
    </section>
  );
}

export default Chat;
