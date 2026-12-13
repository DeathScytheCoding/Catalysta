// Chat panel: holds the conversation's state and wires the core's chat events.
// The view is split into the components under `./chat` (PB-061): controls,
// message list, context meter, and composer.
//
// Pure view layer: it only talks to the Rust core through the chat command/
// event boundary defined in `apps/desktop/src-tauri/src/chat.rs`. All streaming,
// persistence, and queue logic live in the core; this component only renders
// streamed payloads and forwards user actions.
//
// Contract (see `docs/MASTER-SPEC.md` §3):
//   * The core owns the conversation (ARCH-2). `sendChat(profileId,
//     conversationId, text)` sends only the new message; the core builds the
//     request from the ledger, runs the preflight guard, and returns a queue
//     entry id. A guard refusal (`chat-error` with kind `guard`/`budget`) means
//     nothing was sent or recorded, so the message goes back to the input box.
//   * `listen("chat-event", ...)` receives streamed `NormalizedResponse`
//     payloads with full accumulated content after each token batch.
//   * `listen("chat-complete", ...)` / `listen("chat-error", ...)` /
//     `listen("chat-cancelled", ...)` tell the UI when the stream ends so it can
//     finalize the last assistant message.
//   * `cancelChat(entryId)` flags the in-flight request so the stream stops.
//   * `resumeChat(conversationId)` returns ledger items the UI renders from.
//   * The context meter shows the core's calibrated estimate of the next
//     request against the input budget (`getContextUsage`, `chat-complete`).
//   * `chat-warning` reports missing usage or suspected server truncation.
//   * `chat-compacted` says the view was compacted before a turn's request;
//     the chat shows a marker (resumed history shows one per summary item).
//
// Steering (S3-07): the request pipeline is strictly serialized, so a message
// submitted while a turn is streaming is enqueued and runs at the next boundary
// once the in-flight turn stops. The UI therefore still lets the user submit a
// new message while streaming (the queued box is a UI affordance), and only the
// terminal events are gated to the entry id that produced them.
import { useCallback, useEffect, useRef, useState } from 'react';
import { type Event, listen } from '@tauri-apps/api/event';
import './Chat.css';
import {
  type ChatCompactedPayload,
  type ChatCompletePayload,
  type ChatErrorPayload,
  type ChatEventPayload,
  type ChatMessage,
  type ChatUsage,
  type ChatWarningPayload,
  type ContextUsage,
  cancelChat,
  compactedNote,
  createConversation,
  getContextUsage,
  listConversations,
  listProfiles,
  loadAppSettings,
  messagesFromItems,
  type ProviderProfile,
  resumeChat,
  saveProfile,
  sendChat,
} from '../settings';
import ChatControls from './chat/ChatControls';
import Composer from './chat/Composer';
import { ContextTide, TideLine } from './chat/ContextTide';
import MessageList from './chat/MessageList';

export type Profile = ProviderProfile;

type ChatStatus = 'idle' | 'streaming' | 'error' | 'cancelled';

function Chat(): JSX.Element {
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [input, setInput] = useState('');
  const [status, setStatus] = useState<ChatStatus>('idle');
  const [error, setError] = useState('');
  const [usage, setUsage] = useState<ChatUsage | null>(null);
  const [context, setContext] = useState<ContextUsage | null>(null);
  const [warning, setWarning] = useState('');
  const [conversationId, setConversationId] = useState('');
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [selectedProfileId, setSelectedProfileId] = useState('');
  const [statusMsg, setStatusMsg] = useState('');
  // The queue entry id of the in-flight chat, so terminal events can be gated to
  // it and queued/steering messages stay visible.
  const activeEntryIdRef = useRef<number | null>(null);
  // Set while `sendChat` has been called but its entry id has not come back. A
  // turn the guard refuses can end before then, so terminal events that arrive
  // in that window are held here by entry id and replayed once the id is known.
  const awaitingEntryRef = useRef(false);
  const earlyTerminalRef = useRef(new Map<number, () => void>());
  // A queued (steered) message the user typed while streaming; sent once the
  // in-flight turn completes, or at once with "Send now", which stops the
  // reply first. Kept, not sent, when the turn fails or the user stops it.
  const queuedMessageRef = useRef<string | null>(null);
  // Set by "Send now" while streaming: send the queued message once the
  // cancellation it asked for arrives.
  const sendQueuedAfterCancelRef = useRef(false);
  // The latest `onSendQueued`, for the listeners registered once on mount.
  const sendQueuedRef = useRef<() => Promise<void>>(async () => {});

  // Mirror of `status` so the frozen listener callbacks below read the live
  // value instead of the one captured on the first render.
  const statusRef = useRef<ChatStatus>('idle');
  statusRef.current = status;

  // Index of the assistant message streamed in this session; only that message
  // is typed out (resumed history renders instantly). `liveIndexRef` is set when
  // a turn starts, to the index its reply will take.
  const [liveIndex, setLiveIndex] = useState<number | null>(null);
  // Number of messages present when the user cancelled; a "User cancelled." note
  // is drawn after them. UI only: it is never part of the conversation history.
  const [cancelledAfter, setCancelledAfter] = useState<number | null>(null);
  const liveIndexRef = useRef<number | null>(null);
  const messagesRef = useRef<ChatMessage[]>([]);
  messagesRef.current = messages;
  // The text of the turn in flight, restored to the input if the guard refuses it.
  const pendingTextRef = useRef('');

  // Keep the newest content in view unless the user scrolled up to read.
  const listRef = useRef<HTMLOListElement | null>(null);
  const stickToBottomRef = useRef(true);
  const scrollToBottom = useCallback(() => {
    const el = listRef.current;
    if (el && stickToBottomRef.current) {
      el.scrollTop = el.scrollHeight;
    }
  }, []);
  useEffect(() => {
    scrollToBottom();
  }, [messages, status, scrollToBottom]);

  // Load persisted profiles + selected provider, then resume the conversation.
  useEffect(() => {
    // `listen` resolves asynchronously. If the effect is cleaned up first (React
    // StrictMode does this in dev), the listener must be released as soon as it
    // resolves, otherwise it leaks and handles every event twice.
    let disposed = false;
    const unlisteners: Array<() => void> = [];
    const track = (promise: Promise<() => void>) => {
      void promise.then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisteners.push(fn);
        }
      });
    };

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

        // Resume the most recent conversation, or start the first one.
        const conversations = await listConversations();
        const current =
          conversations[conversations.length - 1] ?? (await createConversation('Conversation'));
        setConversationId(current.id);
        const resumed = await resumeChat(current.id);
        setLiveIndex(null);
        setCancelledAfter(null);
        setMessages(messagesFromItems(resumed));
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
      // Only the active turn's reply is shown. While its id is on its way back
      // from `sendChat`, no other turn can be streaming.
      const active = activeEntryIdRef.current;
      const awaitingThis = awaitingEntryRef.current && active === null;
      if (payload.entryId !== active && !awaitingThis) {
        return;
      }
      setUsage(payload.usage);
      const reply: ChatMessage = {
        role: 'assistant',
        content: payload.message.content,
        reasoning: payload.reasoning ?? '',
      };
      setMessages((prev) => {
        const last = prev[prev.length - 1];
        if (last && last.role === 'assistant') {
          return [...prev.slice(0, -1), reply];
        }
        return [...prev, reply];
      });
      // The reply being streamed is always the last message; type it out.
      setLiveIndex(liveIndexRef.current);
    };

    // Run a terminal handler only for the active turn. While its id is still on
    // its way back from `sendChat`, hold the handler until it arrives; events
    // for any other turn (one steered past) are ignored.
    const forActiveTurn = (entryId: number, run: () => void) => {
      if (entryId === activeEntryIdRef.current) {
        run();
      } else if (awaitingEntryRef.current) {
        earlyTerminalRef.current.set(entryId, run);
      }
    };

    // Terminal: stream finished successfully.
    const onComplete = (event: Event<ChatCompletePayload>) => {
      const payload = event.payload;
      forActiveTurn(payload.entryId, () => finishComplete(payload));
    };
    const finishComplete = (payload: ChatCompletePayload) => {
      setUsage(payload.usage);
      setContext(payload.context);
      activeEntryIdRef.current = null;
      if (statusRef.current === 'streaming') {
        setStatus('idle');
      }
      setStatusMsg('');
      if (queuedMessageRef.current !== null) {
        // After React has rendered the finished reply.
        setTimeout(() => void sendQueuedRef.current(), 0);
      }
    };

    // Terminal: stream failed.
    const onError = (event: Event<ChatErrorPayload>) => {
      const payload = event.payload;
      forActiveTurn(payload.entryId, () => finishError(payload));
    };
    const finishError = (payload: ChatErrorPayload) => {
      activeEntryIdRef.current = null;
      setStatus('error');
      setStatusMsg('');
      setError(payload.error || 'Streaming failed.');
      sendQueuedAfterCancelRef.current = false;
      if (payload.kind === 'guard' || payload.kind === 'budget' || payload.kind === 'profile') {
        // Nothing was sent or recorded: take the message back out of the view
        // and return its text to the input box.
        setMessages((prev) => {
          const last = prev[prev.length - 1];
          return last && last.role === 'user' ? prev.slice(0, -1) : prev;
        });
        setInput((current) => current || pendingTextRef.current);
      }
    };

    const onWarning = (event: Event<ChatWarningPayload>) => {
      setWarning(event.payload.message);
    };

    // The view was compacted before the active turn's request. The marker
    // goes just before that turn's message, where the summary sits in the
    // conversation's record.
    const onCompacted = (event: Event<ChatCompactedPayload>) => {
      const payload = event.payload;
      const active = activeEntryIdRef.current;
      if (payload.entryId !== active && !(awaitingEntryRef.current && active === null)) {
        return;
      }
      const note: ChatMessage = { role: 'note', content: compactedNote(payload.replaced) };
      setMessages((prev) => {
        const last = prev[prev.length - 1];
        return last && last.role === 'user' ? [...prev.slice(0, -1), note, last] : [...prev, note];
      });
      if (liveIndexRef.current !== null) {
        liveIndexRef.current += 1;
      }
    };

    // Terminal: stream was cancelled. Distinct from failure so the UI shows a
    // neutral "Cancelled." message instead of an error state.
    const onCancelled = (event: Event<{ entryId: number }>) => {
      forActiveTurn(event.payload.entryId, finishCancelled);
    };
    const finishCancelled = () => {
      activeEntryIdRef.current = null;
      setStatus('cancelled');
      setStatusMsg('');
      setError('');
      // Mark where the turn was cut off, right after the partial reply.
      setCancelledAfter(messagesRef.current.length);
      if (sendQueuedAfterCancelRef.current) {
        sendQueuedAfterCancelRef.current = false;
        setTimeout(() => void sendQueuedRef.current(), 0);
      }
    };

    track(listen<ChatEventPayload>('chat-event', onChat));
    track(listen<ChatCompletePayload>('chat-complete', onComplete));
    track(listen<ChatErrorPayload>('chat-error', onError));
    track(listen<{ entryId: number }>('chat-cancelled', onCancelled));
    track(listen<ChatWarningPayload>('chat-warning', onWarning));
    track(listen<ChatCompactedPayload>('chat-compacted', onCompacted));
    // A profile changed outside settings (thinking detected from a reply).
    track(
      listen<ProviderProfile>('profile-updated', (event) => {
        const updated = event.payload;
        setProfiles((prev) => prev.map((p) => (p.id === updated.id ? updated : p)));
      }),
    );

    return () => {
      disposed = true;
      for (const fn of unlisteners) {
        fn();
      }
    };
  }, []);

  // Make `entryId` the active turn and replay any terminal event that arrived
  // before its id did.
  const trackTurn = useCallback((entryId: number) => {
    awaitingEntryRef.current = false;
    activeEntryIdRef.current = entryId;
    const early = earlyTerminalRef.current.get(entryId);
    earlyTerminalRef.current.clear();
    early?.();
  }, []);

  const onSubmit = useCallback(async () => {
    const trimmed = input.trim();
    if (trimmed === '') {
      return;
    }

    const profileId = selectedProfileId || profiles[0]?.id;
    if (!profileId) {
      setError('Select a provider profile first.');
      return;
    }
    setError('');

    // Steer-by-default: if a turn is already streaming, queue the user's message
    // so it runs at the next boundary once the in-flight turn stops. The core's
    // serialized pipeline guarantees the queued chat runs right after steering.
    if (statusRef.current === 'streaming') {
      queuedMessageRef.current = trimmed;
      setInput('');
      setStatusMsg('Queued. The next turn will send it.');
      return;
    }

    setStatus('streaming');
    // The live line under the reply shows the state (D-053).
    setStatusMsg('');
    setInput('');

    const userMessage: ChatMessage = { role: 'user', content: trimmed };
    const history = [...messages, userMessage];
    liveIndexRef.current = history.length;
    pendingTextRef.current = trimmed;
    setCancelledAfter(null);
    setWarning('');
    stickToBottomRef.current = true;
    setMessages(history);

    try {
      awaitingEntryRef.current = true;
      earlyTerminalRef.current.clear();
      trackTurn(await sendChat(profileId, conversationId, trimmed));
    } catch (err) {
      awaitingEntryRef.current = false;
      activeEntryIdRef.current = null;
      setStatus('error');
      setStatusMsg('');
      setError(String(err instanceof Error ? err.message : err));
    }
  }, [input, profiles, messages, selectedProfileId, conversationId, trackTurn]);

  const onSendQueued = useCallback(async () => {
    const queued = queuedMessageRef.current;
    queuedMessageRef.current = null;
    if (!queued) {
      return;
    }
    // The in-flight turn has ended; start a fresh turn with the queued text.
    const profileId = selectedProfileId || profiles[0]?.id;
    if (!profileId) {
      queuedMessageRef.current = queued;
      setError('Select a provider profile first.');
      return;
    }
    setStatus('streaming');
    // The live line under the reply shows the state (D-053).
    setStatusMsg('');
    setError('');
    setWarning('');

    const userMessage: ChatMessage = { role: 'user', content: queued };
    // The ref, not the render's `messages`: this may run straight after the
    // previous turn finished, before a render.
    const history = [...messagesRef.current, userMessage];
    liveIndexRef.current = history.length;
    pendingTextRef.current = queued;
    setCancelledAfter(null);
    stickToBottomRef.current = true;
    setMessages(history);

    try {
      awaitingEntryRef.current = true;
      earlyTerminalRef.current.clear();
      trackTurn(await sendChat(profileId, conversationId, queued));
    } catch (err) {
      awaitingEntryRef.current = false;
      activeEntryIdRef.current = null;
      setStatus('error');
      setStatusMsg('');
      setError(String(err instanceof Error ? err.message : err));
    }
  }, [profiles, selectedProfileId, conversationId, trackTurn]);
  sendQueuedRef.current = onSendQueued;

  // Refresh the meter when the profile or conversation changes.
  useEffect(() => {
    if (!selectedProfileId || !conversationId) {
      setContext(null);
      return;
    }
    let stale = false;
    getContextUsage(selectedProfileId, conversationId)
      .then((next) => {
        if (!stale) {
          setContext(next);
        }
      })
      .catch(() => {
        if (!stale) {
          setContext(null);
        }
      });
    return () => {
      stale = true;
    };
  }, [selectedProfileId, conversationId]);

  // Thinking and the reasoning level live on the provider profile (they set
  // the reply reserve and what is sent, PR-12, D-035); the chat page edits them
  // in place and refreshes the meter, since the budget changes with them.
  const onModelChange = useCallback(
    async (patch: Partial<ProviderProfile['model']>) => {
      const current = profiles.find((p) => p.id === selectedProfileId);
      if (!current) {
        return;
      }
      const updated: ProviderProfile = {
        ...current,
        model: { ...current.model, ...patch },
      };
      setProfiles((prev) => prev.map((p) => (p.id === updated.id ? updated : p)));
      try {
        await saveProfile(updated);
        if (conversationId) {
          setContext(await getContextUsage(updated.id, conversationId));
        }
      } catch (err) {
        setProfiles((prev) => prev.map((p) => (p.id === current.id ? current : p)));
        setError(String(err instanceof Error ? err.message : err));
      }
    },
    [profiles, selectedProfileId, conversationId],
  );

  const onNewConversation = useCallback(async () => {
    try {
      const created = await createConversation('Conversation');
      setConversationId(created.id);
      setMessages([]);
      setUsage(null);
      setWarning('');
      setError('');
      setStatus('idle');
      setLiveIndex(null);
      setCancelledAfter(null);
    } catch (err) {
      setError(String(err instanceof Error ? err.message : err));
    }
  }, []);

  const onCancel = useCallback(async () => {
    // Leave the active entry id in place: the core answers with a terminal
    // `chat-cancelled` event for it, and the handler ignores events for any other
    // id, so clearing it here would leave the UI stuck in "streaming".
    const entryId = activeEntryIdRef.current;
    if (entryId !== null) {
      setStatusMsg('Cancelling…');
      try {
        await cancelChat(entryId);
      } catch (err) {
        activeEntryIdRef.current = null;
        sendQueuedAfterCancelRef.current = false;
        setStatus('error');
        setStatusMsg('');
        setError(String(err instanceof Error ? err.message : err));
      }
    }
  }, []);

  // "Send now" on a queued message: while a reply streams, stop it first, so
  // the queued message is the next turn rather than a second one in flight.
  const onSendNow = useCallback(() => {
    if (statusRef.current === 'streaming' && activeEntryIdRef.current !== null) {
      sendQueuedAfterCancelRef.current = true;
      void onCancel();
    } else {
      void onSendQueued();
    }
  }, [onCancel, onSendQueued]);

  const selectedProfile = profiles.find((p) => p.id === selectedProfileId) ?? null;
  const streaming = status === 'streaming';

  return (
    <section className="chat" aria-busy={streaming}>
      <header className="chat__header">
        <div className="chat__column">
          <h2>Chat</h2>
          <ChatControls
            profiles={profiles}
            selectedProfileId={selectedProfileId}
            selectedProfile={selectedProfile}
            busy={streaming}
            onSelectProfile={setSelectedProfileId}
            onModelChange={(patch) => void onModelChange(patch)}
            onNewConversation={() => void onNewConversation()}
          />
          {error !== '' && (
            <p className="status status--error" role="alert">
              {error}
            </p>
          )}
          {warning !== '' && (
            <p className="status status--warning" role="status">
              {warning}
            </p>
          )}
          {statusMsg !== '' && (
            <p className="status status--note" role="status">
              {statusMsg}
            </p>
          )}
        </div>
      </header>

      <MessageList
        messages={messages}
        streaming={streaming}
        liveIndex={liveIndex}
        cancelledAfter={cancelledAfter}
        queuedMessage={queuedMessageRef.current}
        onSendNow={onSendNow}
        listRef={listRef}
        onScroll={(el) => {
          stickToBottomRef.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
        }}
        onProgress={scrollToBottom}
      />

      <div className="chat__dock">
        <div className="chat__column">
          {context && <ContextTide context={context} usage={usage} />}
          <Composer
            value={input}
            streaming={streaming}
            onChange={setInput}
            onSubmit={() => void onSubmit()}
            onCancel={() => void onCancel()}
            meter={context ? <TideLine context={context} /> : null}
          />
        </div>
      </div>
    </section>
  );
}

export default Chat;
