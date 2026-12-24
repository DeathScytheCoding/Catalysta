// Frontend representation of the core settings models.
//
// The Rust core owns the settings logic; this module only mirrors the wire
// shapes the Tauri adapter exposes and forwards IPC calls. Field names are
// camelCase on the wire because Tauri 2 converts the core's snake_case
// structs (see `crates/catalysta-core/src/settings/models.rs`).
//
// See `docs/MASTER-SPEC.md` §3 for the pure-view-layer architecture.

import { invoke } from '@tauri-apps/api/core';

/** The API contract a provider implements. */
export type ApiStyle = 'open_ai_compatible';

/** Whether a capability value was discovered or supplied by the user. */
export type CapabilitySource = 'discovered' | 'user_configured';

/** Model capability information for a provider profile. */
export interface CapabilityFlags {
  hasModelList: boolean;
  hasContextWindow: boolean;
  hasUsage: boolean;
  hasToolCall: boolean;
  /** Whether the model can think; null until known (detected or set by the user). */
  canThink: boolean | null;
  /** Where `canThink` came from. */
  canThinkSource: CapabilitySource;
  /** When `canThink` was detected (ms since the epoch), if it was. */
  canThinkDetectedAt: number | null;
  /** Whether the model honors reasoning levels; only the user sets this. */
  hasReasoningLevels: boolean;
}

/** A single model configuration within a provider profile. */
export interface ModelConfig {
  modelId: string;
  contextWindow: number | null;
  contextWindowSource: CapabilitySource;
  maxOutputTokens: number | null;
  /** For chat, the longest gap between parts of a reply once it has started. */
  requestTimeoutMs: number;
  /**
   * For chat, the longest wait for a reply to start, which covers the server
   * reading the prompt (default 5 minutes; 0 means no limit).
   */
  responseStartTimeoutMs: number;
  /** Whether the model should think (the chat page's lightbulb). */
  thinkingEnabled: boolean;
  /** How much the model may reason when thinking is on. */
  reasoningLevel: ReasoningLevel;
  /**
   * Percent added to token estimates until the server first reports usage
   * (default 25). Lower values risk overflowing the window.
   */
  uncalibratedMarginPercent: number;
  /**
   * Context safety margin before compaction, in percent (M, default 10): the
   * input budget is (window − reply reserve) × (1 − M).
   */
  safetyMarginPercent: number;
  /**
   * A fixed thinking budget in tokens instead of the level's window-scaled
   * share (D-059). Not set by the app; kept as loaded when a profile is edited.
   */
  thinkingBudgetTokens?: number | null;
}

/** The default context safety margin, mirroring the core. */
export const DEFAULT_SAFETY_MARGIN_PERCENT = 10;

/** The default wait for a chat reply to start (D-038), in milliseconds. */
export const DEFAULT_RESPONSE_START_TIMEOUT_MS = 300_000;

/** The default allowance before calibration, mirroring the core. */
export const DEFAULT_UNCALIBRATED_MARGIN_PERCENT = 25;

/**
 * How much the model may reason when thinking is on: sent as `reasoning_effort`
 * and sets the reasoning share of the reply reserve. Thinking itself is a
 * separate switch (`thinkingEnabled`).
 */
export type ReasoningLevel = 'low' | 'medium' | 'high';

/**
 * The reasoning levels with the most tokens each reserves, reached at large
 * windows (mirrors `budget.rs`). Smaller windows reserve a share of the window:
 * see `reasoningTokens`.
 */
export const REASONING_LEVELS: {
  value: ReasoningLevel;
  label: string;
  tokens: number;
  divisor: number;
}[] = [
  { value: 'low', label: 'Low', tokens: 512, divisor: 64 },
  { value: 'medium', label: 'Medium', tokens: 2048, divisor: 16 },
  { value: 'high', label: 'High', tokens: 8192, divisor: 8 },
];

/**
 * Tokens a reasoning level reserves for thinking in a window of `window`
 * tokens: a share of the window, at most the level's cap (`allowance_for` in
 * `budget.rs`, D-058). Without a known window, the cap.
 */
export function reasoningTokens(level: ReasoningLevel, window: number | null): number {
  const entry = REASONING_LEVELS.find((l) => l.value === level) ?? REASONING_LEVELS[1];
  if (!window || window <= 0) {
    return entry.tokens;
  }
  return Math.min(Math.floor(window / entry.divisor), entry.tokens);
}

/** Everything needed to connect to an OpenAI-compatible endpoint. */
export interface ProviderProfile {
  id: string;
  name: string;
  apiStyle: ApiStyle;
  baseUrl: string;
  /**
   * A pointer into the OS credential store (`keyring:<id>`), never the key
   * itself. Set the key with `setProfileKey`.
   */
  credentialReference: string;
  model: ModelConfig;
  capabilities: CapabilityFlags;
}

/** Application-level settings. */
export interface AppSettings {
  /** The id of the provider profile selected by default. Empty means none. */
  selectedProviderId: string;
}

// Tauri command names. Tauri registers each command under its literal Rust
// function name and never converts it, so the frontend must call the exact
// snake_case names defined in `apps/desktop/src-tauri/src/tauri_app.rs`.
const SETTINGS_GET_APP = 'settings_get_app';
const SETTINGS_SAVE_APP = 'settings_save_app';
const PROFILES_LIST = 'profiles_list';
const PROFILES_GET = 'profiles_get';
const PROFILES_SAVE = 'profiles_save';
const PROFILES_DELETE = 'profiles_delete';
const PROFILES_SET_KEY = 'profiles_set_key';
const PROFILES_HAS_KEY = 'profiles_has_key';
const PROFILES_WARNINGS = 'profiles_warnings';

async function getSettings<T>(command: string, args: Record<string, unknown>): Promise<T> {
  return invoke<T>(command, args);
}

/** Load the persisted application settings. */
export async function loadAppSettings(): Promise<AppSettings> {
  return getSettings<AppSettings>(SETTINGS_GET_APP, {});
}

/** Persist the application settings. */
export async function saveAppSettings(settings: AppSettings): Promise<void> {
  await invoke<void>(SETTINGS_SAVE_APP, { settings });
}

/** List all persisted provider profiles. */
export async function listProfiles(): Promise<ProviderProfile[]> {
  return getSettings<ProviderProfile[]>(PROFILES_LIST, {});
}

/** Load a single provider profile by id. */
export async function getProfile(id: string): Promise<ProviderProfile | null> {
  const profile = await getSettings<ProviderProfile | null>(PROFILES_GET, { id });
  return profile ?? null;
}

/** Insert or update a provider profile by id. */
export async function saveProfile(profile: ProviderProfile): Promise<void> {
  await invoke<void>(PROFILES_SAVE, { profile });
}

/** Delete a provider profile by id. */
export async function deleteProfile(id: string): Promise<void> {
  await invoke<void>(PROFILES_DELETE, { id });
}

/**
 * Store a profile's API key in the OS credential store; an empty key removes
 * it. The key is never sent back to the frontend.
 */
export async function setProfileKey(id: string, apiKey: string): Promise<void> {
  await invoke<void>(PROFILES_SET_KEY, { id, apiKey });
}

/** Whether a profile has a stored API key. */
export async function profileHasKey(id: string): Promise<boolean> {
  return invoke<boolean>(PROFILES_HAS_KEY, { id });
}

/** Budget warnings for a profile (window size, missing window, overhead). */
export async function profileWarnings(profile: ProviderProfile): Promise<string[]> {
  return invoke<string[]>(PROFILES_WARNINGS, { profile });
}

/** Build a fresh, empty profile with the given id, mirroring `with_id`. */
export function createEmptyProfile(id: string): ProviderProfile {
  return {
    id,
    name: '',
    apiStyle: 'open_ai_compatible',
    baseUrl: '',
    credentialReference: '',
    model: {
      modelId: '',
      contextWindow: null,
      contextWindowSource: 'user_configured',
      maxOutputTokens: null,
      requestTimeoutMs: 30_000,
      responseStartTimeoutMs: DEFAULT_RESPONSE_START_TIMEOUT_MS,
      thinkingEnabled: true,
      reasoningLevel: 'medium',
      uncalibratedMarginPercent: DEFAULT_UNCALIBRATED_MARGIN_PERCENT,
      safetyMarginPercent: DEFAULT_SAFETY_MARGIN_PERCENT,
    },
    capabilities: {
      hasModelList: false,
      hasContextWindow: false,
      hasUsage: false,
      hasToolCall: false,
      canThink: null,
      canThinkSource: 'user_configured',
      canThinkDetectedAt: null,
      hasReasoningLevels: false,
    },
  };
}

/**
 * Validate that a profile has enough information to attempt a connection.
 * Mirrors `ProviderProfile::validate_connectable`. Returns an error message or
 * an empty string when the profile is connectable.
 */
export function validateProfile(profile: ProviderProfile): string {
  if (profile.baseUrl.trim() === '') {
    return 'base URL is required';
  }
  if (profile.model.modelId.trim() === '') {
    return 'model id is required';
  }
  return '';
}

// --- Chat boundary (Sprint 4: the core owns the conversation) ---------------
//
// The frontend sends only the new message; the core builds the request from
// the conversation's ledger, checks it against the input budget (the preflight
// guard), and streams the reply back as Tauri *events*.
//
// Wire-format note: command arguments and returns follow each Rust type's
// serde names (camelCase for `LedgerItem`, `Conversation`, `ContextUsage`), but
// the streamed `chat-event` payload is the core's snake_case
// `NormalizedResponse`, sent verbatim (K-013).

/** A message as the chat view renders it. */
export interface ChatMessage {
  /** `note` is a UI-only marker (for example, a compaction), never sent. */
  role: 'user' | 'assistant' | 'system' | 'note';
  content: string;
  /** The model's thinking text; shown in the UI only, never sent back as context. */
  reasoning?: string;
  /** Tool calls the reply made, with their results (shown collapsed, CH-1). */
  tools?: ToolEntry[];
}

/** One tool call and, once it ran, its result. */
export interface ToolEntry {
  id: string;
  name: string;
  /** The arguments as JSON text. */
  args: string;
  result?: string;
  /** Whether the result reports a failure (a tool error or a non-zero exit). */
  failed?: boolean;
}

/** snake_case usage block inside a `chat-event` / `chat-complete` payload. */
export interface ChatUsage {
  prompt_tokens: number;
  completion_tokens: number;
  total_tokens: number;
}

/** Payload of the streamed `chat-event` (verbatim NormalizedResponse). */
export interface ChatEventPayload {
  /** The queue entry of the turn this snapshot belongs to. */
  entryId: number;
  message: ChatMessage;
  /** Reasoning text accumulated so far (empty when the model sends none). */
  reasoning?: string;
  tool_calls: unknown[];
  usage: ChatUsage;
}

/** How full the conversation's context is, computed by the core. */
export interface ContextUsage {
  /** Calibrated token estimate of the next request's history. */
  estimate: number;
  /** The input budget, or null when the profile has no context window. */
  inputBudget: number | null;
  window: number | null;
}

/** Payload of `chat-started`: the guard passed and the message was recorded. */
export interface ChatStartedPayload {
  entryId: number;
  item: LedgerItem;
  estimate: number;
  inputBudget: number;
}

/** Payload of the terminal `chat-complete` event. */
export interface ChatCompletePayload {
  entryId: number;
  usage: ChatUsage;
  context: ContextUsage;
}

/** Payload of the terminal `chat-error` event. */
export interface ChatErrorPayload {
  entryId: number;
  /**
   * `guard`, `budget` and `profile` mean nothing was sent or recorded.
   * `overflow` means the server rejected the request as too long; the message
   * was recorded.
   */
  kind: 'guard' | 'budget' | 'profile' | 'overflow' | 'provider' | 'storage' | 'cancelled';
  error: string;
}

/** Payload of `chat-compacted`: the view was compacted before a request. */
export interface ChatCompactedPayload {
  entryId: number;
  replaced: number;
  fallback: boolean;
  summaryTokens: number;
}

/** The chat's marker text for a compaction that replaced `replaced` items. */
export function compactedNote(replaced?: number): string {
  const what =
    replaced && replaced > 0
      ? `${replaced} earlier ${replaced === 1 ? 'item was' : 'items were'} summarized`
      : 'Earlier items were summarized';
  return `Context compacted: ${what} so the conversation fits the model's context window. Nothing was deleted.`;
}

/** Payload of `chat-warning`. */
export interface ChatWarningPayload {
  entryId: number;
  warning: { kind: string };
  message: string;
}

/** What a ledger item records. */
export type LedgerItemKind =
  | 'user_message'
  | 'assistant_message'
  | 'reasoning'
  | 'system'
  | 'tool_call'
  | 'tool_result'
  | 'usage_report'
  | 'summary';

/** One immutable item of a conversation's ledger. */
export interface LedgerItem {
  id: string;
  seq: number;
  conversationId: string;
  runId: string;
  turn: number;
  kind: LedgerItemKind;
  content: string;
  tokenEstimate: number;
  /** References: a tool call id, or for a summary the ids it replaced. */
  refs?: string[];
  createdAt: number;
}

/** A conversation. */
export interface Conversation {
  id: string;
  title: string;
  createdAt: number;
}

const CHAT_SEND = 'chat_send';
const CHAT_CANCEL = 'chat_cancel';
const CHAT_RESUME = 'chat_resume';
const CONVERSATIONS_LIST = 'conversations_list';
const CONVERSATION_CREATE = 'conversation_create';
const CONTEXT_USAGE = 'context_usage';
const OPEN_LINK = 'open_link';

/** Open a link in the system browser; the core accepts http, https, and mailto only. */
export async function openLink(url: string): Promise<void> {
  await invoke<void>(OPEN_LINK, { url });
}

/** Whether a tool result reports a failure, as the core's truncation reads it. */
function resultFailed(content: string): boolean {
  if (content.startsWith('error (')) return true;
  const first = content.split('\n', 1)[0];
  return first.startsWith('exit code ') && first.slice('exit code '.length).trim() !== '0';
}

/**
 * Send the next user message of a conversation. Returns the queue entry id so
 * the frontend can cancel it; the turn reports through chat events.
 */
export async function sendChat(
  profileId: string,
  conversationId: string,
  text: string,
): Promise<number> {
  return invoke<number>(CHAT_SEND, { profileId, conversationId, text });
}

/** Cancel a queued or in-flight chat request by its queue entry id. */
export async function cancelChat(entryId: number): Promise<void> {
  await invoke<void>(CHAT_CANCEL, { entryId });
}

/** A conversation's ledger items, in order. */
export async function resumeChat(conversationId: string): Promise<LedgerItem[]> {
  return invoke<LedgerItem[]>(CHAT_RESUME, { conversationId });
}

/** All conversations, oldest first. */
export async function listConversations(): Promise<Conversation[]> {
  return invoke<Conversation[]>(CONVERSATIONS_LIST, {});
}

/** Start a new conversation. */
export async function createConversation(title: string): Promise<Conversation> {
  return invoke<Conversation>(CONVERSATION_CREATE, { title });
}

/** The context meter's numbers for a conversation under a profile. */
export async function getContextUsage(
  profileId: string,
  conversationId: string,
): Promise<ContextUsage> {
  return invoke<ContextUsage>(CONTEXT_USAGE, { profileId, conversationId });
}

/**
 * Rebuild the chat view from ledger items. Reasoning is attached to the reply
 * of the same turn; tool calls are attached to the reply that made them, with
 * their results; usage reports are not shown.
 */
export function messagesFromItems(items: LedgerItem[]): ChatMessage[] {
  const messages: ChatMessage[] = [];
  let pendingReasoning: { turn: number; text: string } | null = null;
  for (const item of items) {
    if (item.kind === 'summary') {
      messages.push({ role: 'note', content: compactedNote(item.refs?.length) });
    } else if (item.kind === 'user_message') {
      messages.push({ role: 'user', content: item.content });
    } else if (item.kind === 'reasoning') {
      pendingReasoning = { turn: item.turn, text: item.content };
    } else if (item.kind === 'tool_call') {
      const last = messages[messages.length - 1];
      if (last?.role === 'assistant') {
        let calls: { id?: string; function_name?: string; arguments?: unknown }[] = [];
        try {
          const parsed: unknown = JSON.parse(item.content);
          if (Array.isArray(parsed)) calls = parsed as typeof calls;
        } catch {
          calls = [];
        }
        last.tools = [
          ...(last.tools ?? []),
          ...calls.map((c, i) => ({
            id: c.id ?? `${item.id}-${i}`,
            name: c.function_name ?? 'tool',
            args: typeof c.arguments === 'string' ? c.arguments : JSON.stringify(c.arguments ?? {}),
          })),
        ];
      }
    } else if (item.kind === 'tool_result') {
      const callId = item.refs?.[0];
      for (let m = messages.length - 1; m >= 0 && callId; m -= 1) {
        const entry = messages[m].tools?.find((t) => t.id === callId);
        if (entry) {
          entry.result = item.content;
          entry.failed = resultFailed(item.content);
          break;
        }
      }
    } else if (item.kind === 'assistant_message') {
      const reasoning =
        pendingReasoning && pendingReasoning.turn === item.turn ? pendingReasoning.text : '';
      pendingReasoning = null;
      messages.push(
        reasoning
          ? { role: 'assistant', content: item.content, reasoning }
          : { role: 'assistant', content: item.content },
      );
    }
  }
  return messages;
}
