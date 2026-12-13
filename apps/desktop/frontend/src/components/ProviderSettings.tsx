import { useCallback, useEffect, useRef, useState } from 'react';
import './ProviderSettings.css';
import {
  AppSettings,
  CapabilityFlags,
  CapabilitySource,
  DEFAULT_SAFETY_MARGIN_PERCENT,
  DEFAULT_UNCALIBRATED_MARGIN_PERCENT,
  ProviderProfile,
  createEmptyProfile,
  deleteProfile,
  listProfiles,
  loadAppSettings,
  profileHasKey,
  profileWarnings,
  saveAppSettings,
  saveProfile,
  setProfileKey,
  validateProfile,
} from '../settings';

/**
 * Provider settings panel.
 *
 * Pure view layer: it only reads/writes through the settings API module and
 * forwards the results to the Tauri command boundary. All persistence and
 * business logic live in the Rust core.
 */
type ViewMode = 'list' | 'edit';

/** A capability checkbox bound to a boolean flag on the profile. */
interface CapabilityToggleProps {
  label: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}

function CapabilityToggle({ label, checked, onChange }: CapabilityToggleProps): JSX.Element {
  return (
    <label className="checkbox">
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      <span>{label}</span>
    </label>
  );
}

function ProviderSettings(): JSX.Element {
  const [profiles, setProfiles] = useState<ProviderProfile[]>([]);
  const [settings, setSettings] = useState<AppSettings>({ selectedProviderId: '' });
  const [view, setView] = useState<ViewMode>('list');
  const [editing, setEditing] = useState<ProviderProfile>(createEmptyProfile(''));
  const [status, setStatus] = useState('');
  const [error, setError] = useState('');
  const [saving, setSaving] = useState(false);
  // A newly typed API key; it goes to the OS credential store on save and is
  // never read back (DA-5).
  const [apiKey, setApiKey] = useState('');
  const [hasKey, setHasKey] = useState(false);
  const [warnings, setWarnings] = useState<string[]>([]);

  const load = useCallback(async () => {
    try {
      const [list, app] = await Promise.all([listProfiles(), loadAppSettings()]);
      setProfiles(list);
      setSettings(app);
      setError('');
    } catch (err) {
      setError(String(err instanceof Error ? err.message : err));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const beginEdit = useCallback((profile: ProviderProfile) => {
    setView('edit');
    setEditing(profile);
    setApiKey('');
    setHasKey(false);
    setStatus('');
    setError('');
    profileHasKey(profile.id)
      .then(setHasKey)
      .catch(() => setHasKey(false));
  }, []);

  const beginNew = useCallback(() => {
    setView('edit');
    setEditing(createEmptyProfile(`profile-${Date.now()}`));
    setApiKey('');
    setHasKey(false);
    setStatus('');
    setError('');
  }, []);

  const cancelEdit = useCallback(() => {
    setView('list');
    setEditing(createEmptyProfile(''));
    setStatus('');
    setError('');
  }, []);

  const updateEditing = useCallback(
    (patch: Partial<ProviderProfile>) => setEditing((prev) => ({ ...prev, ...patch })),
    [],
  );

  const updateModel = useCallback(
    (patch: Partial<ProviderProfile['model']>) =>
      setEditing((prev) => ({ ...prev, model: { ...prev.model, ...patch } })),
    [],
  );

  const updateCapabilities = useCallback(
    (patch: Partial<CapabilityFlags>) =>
      setEditing((prev) => ({ ...prev, capabilities: { ...prev.capabilities, ...patch } })),
    [],
  );

  // Budget warnings (missing or small window, CX-8) for the profile being edited.
  useEffect(() => {
    if (view !== 'edit') {
      setWarnings([]);
      return;
    }
    let stale = false;
    profileWarnings(editing)
      .then((next) => {
        if (!stale) {
          setWarnings(next);
        }
      })
      .catch(() => {
        if (!stale) {
          setWarnings([]);
        }
      });
    return () => {
      stale = true;
    };
  }, [view, editing]);

  const removeKey = useCallback(async () => {
    try {
      await setProfileKey(editing.id, '');
      setHasKey(false);
      setEditing((prev) => ({ ...prev, credentialReference: '' }));
      setStatus('API key removed');
    } catch (err) {
      setError(String(err instanceof Error ? err.message : err));
    }
  }, [editing.id]);

  const persist = useCallback(async () => {
    const validationError = validateProfile(editing);
    if (validationError !== '') {
      setError(validationError);
      return;
    }
    setSaving(true);
    setError('');
    setStatus('');
    try {
      await saveProfile(editing);
      if (apiKey.trim() !== '') {
        await setProfileKey(editing.id, apiKey.trim());
        setApiKey('');
      }
      setStatus('Profile saved');
      await load();
      setView('list');
    } catch (err) {
      setError(String(err instanceof Error ? err.message : err));
    } finally {
      setSaving(false);
    }
  }, [editing, apiKey, load]);

  const selectProfile = useCallback(
    async (id: string) => {
      if (id === settings.selectedProviderId) {
        return;
      }
      try {
        const next: AppSettings = { selectedProviderId: id };
        await saveAppSettings(next);
        setSettings(next);
        setStatus('Provider selected');
      } catch (err) {
        setError(String(err instanceof Error ? err.message : err));
      }
    },
    [settings.selectedProviderId],
  );

  const removeProfile = useCallback(
    async (id: string) => {
      try {
        await deleteProfile(id);
        const next: AppSettings = { selectedProviderId: '' };
        setSettings(next);
        await load();
        setStatus('Profile deleted');
      } catch (err) {
        setError(String(err instanceof Error ? err.message : err));
      }
    },
    [load],
  );

  const selectedId = settings.selectedProviderId;

  return (
    <section className="provider-settings" aria-busy={saving}>
      <header className="provider-settings__header">
        <h2>Provider settings</h2>
        {view === 'list' && (
          <button type="button" className="button button--primary" onClick={beginNew}>
            New profile
          </button>
        )}
      </header>

      {error !== '' && (
        <p className="status status--error" role="alert">
          {error}
        </p>
      )}
      {status !== '' && (
        <p className="status status--ok" role="status">
          {status}
        </p>
      )}

      {view === 'list' ? (
        <ProfileListView
          profiles={profiles}
          selectedId={selectedId}
          onSelect={selectProfile}
          onEdit={beginEdit}
          onDelete={removeProfile}
        />
      ) : (
        <ProfileEditor
          profile={editing}
          saving={saving}
          onUpdate={updateEditing}
          onUpdateModel={updateModel}
          onUpdateCapabilities={updateCapabilities}
          onPersist={persist}
          onCancel={cancelEdit}
          apiKey={apiKey}
          hasKey={hasKey}
          onApiKeyChange={setApiKey}
          onRemoveKey={removeKey}
          warnings={warnings}
        />
      )}
    </section>
  );
}

interface ProfileListViewProps {
  profiles: ProviderProfile[];
  selectedId: string;
  onSelect: (id: string) => Promise<void>;
  onEdit: (profile: ProviderProfile) => void;
  onDelete: (id: string) => Promise<void>;
}

function ProfileListView({
  profiles,
  selectedId,
  onSelect,
  onEdit,
  onDelete,
}: ProfileListViewProps): JSX.Element {
  if (profiles.length === 0) {
    return <p className="empty">No provider profiles yet. Create one to connect.</p>;
  }

  return (
    <ul className="profile-list">
      {profiles.map((profile) => (
        <li
          key={profile.id}
          className={`profile-item${profile.id === selectedId ? ' profile-item--selected' : ''}`}
        >
          <div className="profile-item__meta">
            <span className="profile-item__name">{profile.name || profile.id || '(unnamed)'}</span>
            <span className="profile-item__url">{profile.baseUrl || 'no URL'}</span>
            <span className="profile-item__model">{profile.model.modelId || 'no model'}</span>
          </div>
          <div className="profile-item__actions">
            <label className="checkbox" title="Use for new chats">
              <input
                type="radio"
                name="selected-provider"
                checked={profile.id === selectedId}
                onChange={() => {
                  void onSelect(profile.id);
                }}
              />
            </label>
            <button
              type="button"
              className="button button--quiet button--small"
              onClick={() => onEdit(profile)}
            >
              Edit
            </button>
            <button
              type="button"
              className="button button--quiet button--small"
              onClick={() => void onDelete(profile.id)}
            >
              Delete
            </button>
          </div>
        </li>
      ))}
    </ul>
  );
}

/** Where the "can think" value came from, in words. */
function canThinkOrigin(caps: CapabilityFlags): string {
  if (caps.canThink === null) {
    return 'Not known yet. Catalysta marks it automatically the first time a reply contains thinking.';
  }
  if (caps.canThinkSource === 'discovered' && caps.canThinkDetectedAt !== null) {
    const when = new Date(caps.canThinkDetectedAt).toLocaleDateString(undefined, {
      year: 'numeric',
      month: 'short',
      day: 'numeric',
    });
    return `Detected from a reply on ${when}.`;
  }
  return 'Set by you.';
}

/**
 * The model's thinking capabilities (D-036): "can think" (unknown until
 * detected or set, shown as a half-checked box) and "has reasoning levels"
 * (set by the user only). They decide which controls the chat page shows.
 */
function ThinkingCapabilities({
  capabilities: caps,
  onUpdateCapabilities,
}: {
  capabilities: CapabilityFlags;
  onUpdateCapabilities: (patch: Partial<CapabilityFlags>) => void;
}): JSX.Element {
  const canThinkRef = useRef<HTMLInputElement | null>(null);
  useEffect(() => {
    if (canThinkRef.current) {
      canThinkRef.current.indeterminate = caps.canThink === null;
    }
  }, [caps.canThink]);

  return (
    <div className="field field--capabilities" aria-label="thinking capabilities">
      <span>Thinking</span>
      <label className="checkbox">
        <input
          ref={canThinkRef}
          type="checkbox"
          aria-label="Can think"
          checked={caps.canThink === true}
          onChange={(e) =>
            onUpdateCapabilities({
              canThink: e.target.checked,
              canThinkSource: 'user_configured',
              canThinkDetectedAt: null,
            })
          }
        />
        <span>Can think</span>
      </label>
      <span className="field__hint">
        {canThinkOrigin(caps)} When off, the chat page hides the thinking switch.{' '}
        {caps.canThink !== null && (
          <button
            type="button"
            className="button button--link"
            onClick={() =>
              onUpdateCapabilities({
                canThink: null,
                canThinkSource: 'user_configured',
                canThinkDetectedAt: null,
              })
            }
          >
            Detect automatically
          </button>
        )}
      </span>
      <label className="checkbox">
        <input
          type="checkbox"
          aria-label="Has reasoning levels"
          checked={caps.hasReasoningLevels}
          onChange={(e) => onUpdateCapabilities({ hasReasoningLevels: e.target.checked })}
        />
        <span>Has reasoning levels</span>
      </label>
      <span className="field__hint">
        Tick if the model honors <code>reasoning_effort</code> (for example gpt-oss). Catalysta
        cannot detect this, because servers accept the setting even when the model ignores it. When
        off, the chat page hides the Low/Medium/High selector.
      </span>
    </div>
  );
}

interface ProfileEditorProps {
  profile: ProviderProfile;
  saving: boolean;
  onUpdate: (patch: Partial<ProviderProfile>) => void;
  onUpdateModel: (patch: Partial<ProviderProfile['model']>) => void;
  onUpdateCapabilities: (patch: Partial<CapabilityFlags>) => void;
  onPersist: () => Promise<void>;
  onCancel: () => void;
  apiKey: string;
  hasKey: boolean;
  onApiKeyChange: (next: string) => void;
  onRemoveKey: () => Promise<void>;
  warnings: string[];
}

/** A 0–100% slider with its current value shown beside the label. */
function PercentSlider({
  id,
  label,
  value,
  onChange,
  hint,
}: {
  id: string;
  label: string;
  value: number;
  onChange: (value: number) => void;
  hint: React.ReactNode;
}): JSX.Element {
  return (
    <div className="field field--slider">
      <label htmlFor={id}>
        {label}: <output htmlFor={id}>{value}%</output>
      </label>
      <input
        id={id}
        type="range"
        min={0}
        max={100}
        step={1}
        value={value}
        aria-label={label}
        aria-valuetext={`${value}%`}
        onChange={(e) => onChange(Number(e.target.value))}
      />
      <span className="field__hint">{hint}</span>
    </div>
  );
}

function ProfileEditor({
  profile,
  saving,
  onUpdate,
  onUpdateModel,
  onUpdateCapabilities,
  onPersist,
  onCancel,
  apiKey,
  hasKey,
  onApiKeyChange,
  onRemoveKey,
  warnings,
}: ProfileEditorProps): JSX.Element {
  type FlagKey = 'hasModelList' | 'hasContextWindow' | 'hasUsage' | 'hasToolCall';
  const capabilities: { key: FlagKey; label: string }[] = [
    { key: 'hasModelList', label: 'Model list' },
    { key: 'hasContextWindow', label: 'Context window metadata' },
    { key: 'hasUsage', label: 'Usage statistics' },
    { key: 'hasToolCall', label: 'Tool calls' },
  ];

  const setCapability = (key: FlagKey, checked: boolean): Partial<CapabilityFlags> => ({
    [key]: checked,
  });

  return (
    <form
      className="profile-editor"
      onSubmit={(e) => {
        e.preventDefault();
        void onPersist();
      }}
    >
      <div className="field">
        <label htmlFor="profile-name">Name</label>
        <input
          id="profile-name"
          value={profile.name}
          aria-label="profile name"
          onChange={(e) => onUpdate({ name: e.target.value })}
        />
      </div>

      <section className="section" aria-label="endpoint">
        <h3 className="section__title">Endpoint</h3>

        <div className="field">
          <label htmlFor="profile-url">Base URL</label>
          <input
            id="profile-url"
            value={profile.baseUrl}
            aria-label="provider base URL"
            placeholder="http://localhost:1234"
            onChange={(e) => onUpdate({ baseUrl: e.target.value })}
          />
          <span className="field__hint">
            OpenAI-compatible base URL. The core adds <code>/v1</code> automatically, so enter the
            host only — for example <code>http://localhost:1234</code> targets{' '}
            <code>/v1/models</code>. Do not include <code>/v1</code> yourself.
          </span>
        </div>

        <div className="field">
          <label htmlFor="profile-model">Model id</label>
          <input
            id="profile-model"
            value={profile.model.modelId}
            aria-label="model id"
            onChange={(e) => onUpdateModel({ modelId: e.target.value })}
          />
          <span className="field__hint">
            The model name sent in the chat request, for example <code>gpt-4o</code> or{' '}
            <code>lmstudio-ai/llama-3</code>. This is the model identifier, not an endpoint.
          </span>
        </div>

        <div className="field">
          <label htmlFor="profile-api-key">API key (optional)</label>
          <input
            id="profile-api-key"
            type="password"
            autoComplete="off"
            value={apiKey}
            aria-label="API key"
            placeholder={
              hasKey ? 'A key is stored; type to replace it' : 'Not needed for local servers'
            }
            onChange={(e) => onApiKeyChange(e.target.value)}
          />
          <span className="field__hint">
            Stored in the Windows Credential Manager, never in Catalysta&apos;s database, and never
            shown again.
          </span>
          {hasKey && (
            <button
              type="button"
              className="button button--small field__action"
              onClick={() => void onRemoveKey()}
            >
              Remove stored key
            </button>
          )}
        </div>
      </section>

      <section className="section" aria-label="limits">
        <h3 className="section__title">Limits</h3>
        <div className="field-row">
          <div className="field">
            <label htmlFor="profile-timeout">Request timeout (ms)</label>
            <input
              id="profile-timeout"
              type="number"
              min={0}
              value={profile.model.requestTimeoutMs}
              aria-label="request timeout milliseconds"
              onChange={(e) => {
                const raw = Number(e.target.value);
                onUpdateModel({ requestTimeoutMs: Number.isNaN(raw) ? 0 : raw });
              }}
            />
            <span className="field__hint">
              For chat, the longest wait for the next part of a reply once it has started. A reply
              can take as long as it needs while it keeps streaming.
            </span>
          </div>

          <div className="field">
            <label htmlFor="profile-start-timeout">Response start timeout (seconds)</label>
            <input
              id="profile-start-timeout"
              type="number"
              min={0}
              value={Math.round(profile.model.responseStartTimeoutMs / 1000)}
              aria-label="response start timeout seconds"
              onChange={(e) => {
                const raw = Number(e.target.value);
                onUpdateModel({
                  responseStartTimeoutMs: Number.isNaN(raw) ? 0 : Math.max(0, raw) * 1000,
                });
              }}
            />
            <span className="field__hint">
              For chat, the longest wait for a reply to start. A local server may take minutes to
              read a long conversation before it writes anything. 0 waits without a limit.
            </span>
          </div>
        </div>
        <div className="field-row">
          <div className="field">
            <label htmlFor="profile-context-window">Context window (tokens, optional)</label>
            <input
              id="profile-context-window"
              type="number"
              min={0}
              value={profile.model.contextWindow ?? ''}
              aria-label="context window in tokens"
              onChange={(e) => {
                const raw = e.target.value;
                onUpdateModel({
                  contextWindow: raw === '' ? null : Number(raw),
                  contextWindowSource: 'user_configured' as CapabilitySource,
                });
              }}
            />
          </div>

          <div className="field">
            <label htmlFor="profile-max-tokens">Max output tokens (optional)</label>
            <input
              id="profile-max-tokens"
              type="number"
              min={0}
              value={profile.model.maxOutputTokens ?? ''}
              aria-label="max output tokens"
              onChange={(e) => {
                const raw = e.target.value;
                onUpdateModel({ maxOutputTokens: raw === '' ? null : Number(raw) });
              }}
            />
          </div>
        </div>
      </section>

      <section className="section" aria-label="context budget">
        <h3 className="section__title">Context budget</h3>
        <PercentSlider
          id="profile-safety-margin"
          label="Context safety margin before compaction"
          value={profile.model.safetyMarginPercent ?? DEFAULT_SAFETY_MARGIN_PERCENT}
          onChange={(value) => onUpdateModel({ safetyMarginPercent: value })}
          hint={
            <>
              Share of the context window, after the reply reserve, kept free as a buffer. A request
              that would cut into it is not sent; once compaction arrives, the conversation is
              shrunk instead. Default {DEFAULT_SAFETY_MARGIN_PERCENT}%.
            </>
          }
        />

        <PercentSlider
          id="profile-uncalibrated-margin"
          label="Token estimate allowance before calibration"
          value={profile.model.uncalibratedMarginPercent ?? DEFAULT_UNCALIBRATED_MARGIN_PERCENT}
          onChange={(value) => onUpdateModel({ uncalibratedMarginPercent: value })}
          hint={
            <>
              Catalysta counts tokens with its own tokenizer, which can differ from the model
              server&apos;s. Until the server reports how many tokens a request used, estimates are
              raised by this much. Once usage is reported, Catalysta calibrates to the server and
              this no longer applies. Default {DEFAULT_UNCALIBRATED_MARGIN_PERCENT}%.
            </>
          }
        />

        {warnings.length > 0 && (
          <ul className="status status--warning" aria-label="budget warnings">
            {warnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
        )}
      </section>

      <section className="section" aria-label="capabilities">
        <h3 className="section__title">Capabilities</h3>
        <div className="field field--capabilities">
          <span>Discovered capabilities</span>
          <div className="capabilities">
            {capabilities.map((cap) => (
              <CapabilityToggle
                key={cap.key}
                label={cap.label}
                checked={profile.capabilities[cap.key]}
                onChange={(checked) => onUpdateCapabilities(setCapability(cap.key, checked))}
              />
            ))}
          </div>
        </div>

        <ThinkingCapabilities
          capabilities={profile.capabilities}
          onUpdateCapabilities={onUpdateCapabilities}
        />
      </section>

      <div className="profile-editor__actions">
        <button type="submit" className="button button--primary" disabled={saving}>
          {saving ? 'Saving…' : 'Save'}
        </button>
        <button type="button" className="button" onClick={onCancel} disabled={saving}>
          Cancel
        </button>
      </div>
    </form>
  );
}

export default ProviderSettings;
