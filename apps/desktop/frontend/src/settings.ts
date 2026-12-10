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
}

/** A single model configuration within a provider profile. */
export interface ModelConfig {
  modelId: string;
  contextWindow: number | null;
  contextWindowSource: CapabilitySource;
  maxOutputTokens: number | null;
  requestTimeoutMs: number;
}

/** Everything needed to connect to an OpenAI-compatible endpoint. */
export interface ProviderProfile {
  id: string;
  name: string;
  apiStyle: ApiStyle;
  baseUrl: string;
  /** A reference to the stored credential, never the key itself. */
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
    },
    capabilities: {
      hasModelList: false,
      hasContextWindow: false,
      hasUsage: false,
      hasToolCall: false,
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

// --- Chat boundary (S3-09 / S3-10) -------------------------------------------
//
// The chat command emits streamed responses as Tauri *events*, not command
// returns. Per the ARCH boundary, the frontend never talks to the provider
// directly; it invokes `chat`/`chat_cancel` and subscribes to the events the
// core emits.
//
// Wire-format note: command *arguments and returns* are camelCased by Tauri 2,
// but event *payloads* are sent verbatim. `chat-event` therefore carries the
// core's snake_case `NormalizedResponse` (see
// `crates/catalysta-core/src/conversation/models.rs`), while `chat_resume`'s
// `Event[]` return is camelCased.

/** A normalized message as it crosses the chat boundary (snake_case role). */
export interface ChatMessage {
  role: 'user' | 'assistant' | 'system';
  content: string;
  /** The model's thinking text; shown in the UI only, never sent back as context. */
  reasoning?: string;
}

/** snake_case usage block inside a `chat-event` / `chat-complete` payload. */
export interface ChatUsage {
  prompt_tokens: number;
  completion_tokens: number;
  total_tokens: number;
}

/** Payload of the streamed `chat-event` (verbatim NormalizedResponse). */
export interface ChatEventPayload {
  message: ChatMessage;
  /** Reasoning text accumulated so far (empty when the model sends none). */
  reasoning?: string;
  tool_calls: unknown[];
  usage: ChatUsage;
}

/** Payload of the terminal `chat-complete` event. */
export interface ChatCompletePayload {
  entryId: number;
  usage: ChatUsage;
}

/** Payload of the terminal `chat-error` event. */
export interface ChatErrorPayload {
  entryId: number;
  error: string;
}

/** A persisted conversation event returned by `chat_resume` (camelCase). */
export interface ChatEvent {
  id: number;
  kind: string;
  payload: Record<string, unknown>;
  createdAt: number;
}

const CHAT = 'chat';
const CHAT_CANCEL = 'chat_cancel';
const CHAT_RESUME = 'chat_resume';

/**
 * Start a streamed chat through the serialized request pipeline. Returns the
 * assigned queue entry id so the frontend can cancel it.
 */
export async function startChat(profileId: string, messages: ChatMessage[]): Promise<number> {
  // Reasoning is display-only: send just role and content to the model.
  const wire = messages.map(({ role, content }) => ({ role, content }));
  return invoke<number>(CHAT, { profileId, messages: wire });
}

/** Cancel a queued or in-flight chat request by its queue entry id. */
export async function cancelChat(entryId: number): Promise<void> {
  await invoke<void>(CHAT_CANCEL, { entryId });
}

/** Resume a conversation by returning all persisted events. */
export async function resumeChat(): Promise<ChatEvent[]> {
  return getSettings<ChatEvent[]>(CHAT_RESUME, {});
}
