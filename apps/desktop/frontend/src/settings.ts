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
