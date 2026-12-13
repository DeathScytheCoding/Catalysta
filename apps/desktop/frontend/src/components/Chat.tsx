// Chat panel for the Catalysta sprint-3 demo.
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
import { Fragment, useCallback, useEffect, useRef, useState } from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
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
  REASONING_LEVELS,
  type ReasoningLevel,
  resumeChat,
  saveProfile,
  sendChat,
} from '../settings';

export type Profile = ProviderProfile;

type ChatStatus = 'idle' | 'streaming' | 'error' | 'cancelled';

function formatContext(context: ContextUsage, usage: ChatUsage | null): string {
  const budget =
    context.inputBudget !== null
      ? `~${context.estimate} of ${context.inputBudget} input tokens`
      : `~${context.estimate} tokens · no context window set`;
  const last = usage
    ? ` · last reply: in ${usage.prompt_tokens} / out ${usage.completion_tokens}`
    : '';
  return `${budget}${last}`;
}

/**
 * Markdown for chat replies, rendered safely (PI-8, minimal form).
 *
 * Raw HTML is dropped, images never load (remote resources are blocked), and
 * links are shown as text with their destination instead of being clickable, so
 * a reply cannot navigate the app or fetch anything. The full safe-rendering
 * work (Unicode-trick flagging, opening links on click) is PB-053.
 */
function SafeMarkdown({ text }: { text: string }): JSX.Element {
  return (
    <div className="chat__markdown">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        skipHtml
        components={{
          img: ({ alt }) => <span className="chat__blocked">[image{alt ? `: ${alt}` : ''}]</span>,
          a: ({ href, children }) => (
            <span className="chat__link" title={href}>
              {children}
              {href ? <span className="chat__link__url"> ({href})</span> : null}
            </span>
          ),
        }}
      >
        {text}
      </ReactMarkdown>
    </div>
  );
}

/**
 * Reveals `text` progressively, like a terminal agent typing its reply.
 *
 * Tokens arrive in bursts, so the revealed length chases the received length at
 * a rate proportional to the backlog: smooth when the stream is slow, quick to
 * catch up when it is fast. It keeps typing after the stream ends until it has
 * shown everything, and shows a blinking cursor while it is still working.
 */
function Typewriter({
  text,
  streaming,
  onProgress,
}: {
  text: string;
  streaming: boolean;
  onProgress: () => void;
}): JSX.Element {
  const [shown, setShown] = useState(0);
  const shownRef = useRef(0);
  const textRef = useRef(text);
  textRef.current = text;

  useEffect(() => {
    let frame = 0;
    const tick = () => {
      const target = textRef.current.length;
      if (shownRef.current > target) {
        shownRef.current = target;
      }
      const backlog = target - shownRef.current;
      if (backlog > 0) {
        shownRef.current += Math.max(1, Math.ceil(backlog * 0.08));
        setShown(shownRef.current);
        onProgress();
      }
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [onProgress]);

  const done = shown >= text.length;
  return (
    <>
      <SafeMarkdown text={text.slice(0, shown)} />
      {(streaming || !done) && <span className="chat__cursor">▍</span>}
    </>
  );
}

/**
 * Copy `text` to the clipboard as-is: the reply's raw markdown, so symbols such
 * as `**` and `#` are kept. Falls back to a hidden text area and the copy
 * command where the async clipboard API is unavailable.
 */
async function copyText(text: string): Promise<void> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return;
    }
  } catch {
    // Fall through to the fallback below.
  }
  const area = document.createElement('textarea');
  area.value = text;
  area.setAttribute('readonly', '');
  area.style.position = 'fixed';
  area.style.opacity = '0';
  document.body.appendChild(area);
  area.select();
  const ok = document.execCommand('copy');
  document.body.removeChild(area);
  if (!ok) {
    throw new Error('copy failed');
  }
}

/** A small button under a reply that copies its raw markdown. */
function CopyButton({ text }: { text: string }): JSX.Element {
  const [state, setState] = useState<'idle' | 'copied' | 'failed'>('idle');
  useEffect(() => {
    if (state === 'idle') {
      return;
    }
    const timer = setTimeout(() => setState('idle'), 1500);
    return () => clearTimeout(timer);
  }, [state]);
  return (
    <div className="chat__reply-actions">
      <button
        type="button"
        className="chat__copy"
        title="Copy the reply as plain text, with its markdown"
        onClick={() => {
          copyText(text)
            .then(() => setState('copied'))
            .catch(() => setState('failed'));
        }}
      >
        {state === 'copied' ? 'Copied' : state === 'failed' ? 'Copy failed' : 'Copy'}
      </button>
    </div>
  );
}

/** A lightbulb outline, for the thinking switch. */
function LightbulbIcon(): JSX.Element {
  return (
    <svg
      viewBox="0 0 24 24"
      width="16"
      height="16"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      <path d="M9 18h6" />
      <path d="M10 22h4" />
      <path d="M12 2a7 7 0 0 0-4 12.7c.6.5 1 1.3 1 2.1V17h6v-.2c0-.8.4-1.6 1-2.1A7 7 0 0 0 12 2z" />
    </svg>
  );
}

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
    setStatusMsg('Streaming…');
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
    setStatusMsg('Streaming…');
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
  const thinkingOn = selectedProfile?.model.thinkingEnabled ?? true;
  // Controls only appear when they can do something (D-036): the switch unless
  // the model is known not to think, the levels only for models that have them.
  const canThink = selectedProfile?.capabilities.canThink !== false;
  const showLevels = canThink && (selectedProfile?.capabilities.hasReasoningLevels ?? false);
  const usagePercent =
    context && context.inputBudget && context.inputBudget > 0
      ? Math.min(100, (context.estimate / context.inputBudget) * 100)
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
          {canThink && (
            <button
              type="button"
              className={`chat__thinking${thinkingOn ? ' chat__thinking--on' : ''}`}
              aria-label="Thinking"
              aria-pressed={thinkingOn}
              title={
                thinkingOn
                  ? 'Thinking is on. Click to ask the model not to think.'
                  : 'Thinking is off. Click to let the model think.'
              }
              onClick={() => void onModelChange({ thinkingEnabled: !thinkingOn })}
              disabled={status === 'streaming' || !selectedProfile}
            >
              <LightbulbIcon />
            </button>
          )}
          {showLevels && (
            <>
              <label htmlFor="chat-reasoning">Reasoning</label>
              <select
                id="chat-reasoning"
                aria-label="reasoning level"
                value={selectedProfile?.model.reasoningLevel ?? 'medium'}
                onChange={(e) =>
                  void onModelChange({ reasoningLevel: e.target.value as ReasoningLevel })
                }
                disabled={status === 'streaming' || !selectedProfile || !thinkingOn}
                title="Sent to the model as reasoning_effort, and keeps this many tokens free in the context window for its thinking"
              >
                {REASONING_LEVELS.map((level) => (
                  <option key={level.value} value={level.value}>
                    {level.label} ({level.tokens.toLocaleString('en-US')} tokens)
                  </option>
                ))}
              </select>
            </>
          )}
          <button
            type="button"
            className="button"
            onClick={() => void onNewConversation()}
            disabled={status === 'streaming'}
          >
            New conversation
          </button>
        </div>
      </header>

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

      <ol
        className="chat__messages"
        ref={listRef}
        onScroll={(e) => {
          const el = e.currentTarget;
          stickToBottomRef.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
        }}
      >
        {messages.map((message, index) => (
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
                    <summary>
                      {status === 'streaming' && index === messages.length - 1 && !message.content
                        ? 'Thinking…'
                        : 'Thought'}
                    </summary>
                    <div className="chat__thought__body">{message.reasoning}</div>
                  </details>
                ) : null}
                <div className="chat__reply">
                  {index === liveIndex ? (
                    <Typewriter
                      text={message.content}
                      streaming={status === 'streaming'}
                      onProgress={scrollToBottom}
                    />
                  ) : (
                    <SafeMarkdown text={message.content} />
                  )}
                </div>
                {message.content !== '' &&
                  !(status === 'streaming' && index === messages.length - 1) && (
                    <CopyButton text={message.content} />
                  )}
              </li>
            )}
            {cancelledAfter === index + 1 && (
              <li className="chat__message chat__note" role="status">
                User cancelled.
              </li>
            )}
          </Fragment>
        ))}
        {status === 'streaming' && messages[messages.length - 1]?.role !== 'assistant' && (
          <li className="chat__message chat__message--assistant chat__message--streaming">
            <div className="chat__reply">
              <span className="chat__cursor">▍</span>
            </div>
          </li>
        )}
        {queuedMessageRef.current !== null && (
          <li className="chat__message chat__message--queued" aria-live="polite">
            <div className="chat__message__role">Queued</div>
            <div className="chat__message__content">
              {queuedMessageRef.current}
              <button
                type="button"
                className="button button--queued"
                onClick={onSendNow}
                aria-label="Send queued message now"
              >
                Send now
              </button>
            </div>
          </li>
        )}
      </ol>

      {context && (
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
          <span className="chat__context__label">{formatContext(context, usage)}</span>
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
