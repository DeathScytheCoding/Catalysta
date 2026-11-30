import { useCallback, useEffect, useState } from 'react';
import './ProviderSettings.css';
import {
  AppSettings,
  CapabilityFlags,
  CapabilitySource,
  ProviderProfile,
  createEmptyProfile,
  deleteProfile,
  listProfiles,
  loadAppSettings,
  saveAppSettings,
  saveProfile,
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
    setStatus('');
    setError('');
  }, []);

  const beginNew = useCallback(() => {
    setView('edit');
    setEditing(createEmptyProfile(`profile-${Date.now()}`));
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
      setStatus('Profile saved');
      await load();
      setView('list');
    } catch (err) {
      setError(String(err instanceof Error ? err.message : err));
    } finally {
      setSaving(false);
    }
  }, [editing, load]);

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
            <span className="profile-item__name">
              {profile.name || profile.id || '(unnamed)'}
            </span>
            <span className="profile-item__url">{profile.baseUrl || 'no URL'}</span>
            <span className="profile-item__model">{profile.model.modelId || 'no model'}</span>
          </div>
          <div className="profile-item__actions">
            <label className="checkbox">
              <input
                type="radio"
                name="selected-provider"
                checked={profile.id === selectedId}
                onChange={() => {
                  void onSelect(profile.id);
                }}
              />
            </label>
            <button type="button" onClick={() => onEdit(profile)}>
              Edit
            </button>
            <button type="button" onClick={() => void onDelete(profile.id)}>
              Delete
            </button>
          </div>
        </li>
      ))}
    </ul>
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
}

function ProfileEditor({
  profile,
  saving,
  onUpdate,
  onUpdateModel,
  onUpdateCapabilities,
  onPersist,
  onCancel,
}: ProfileEditorProps): JSX.Element {
  const capabilities: { key: keyof CapabilityFlags; label: string }[] = [
    { key: 'hasModelList', label: 'Model list' },
    { key: 'hasContextWindow', label: 'Context window metadata' },
    { key: 'hasUsage', label: 'Usage statistics' },
    { key: 'hasToolCall', label: 'Tool calls' },
  ];

  const setCapability = (key: keyof CapabilityFlags, checked: boolean): CapabilityFlags => ({
    hasModelList: key === 'hasModelList' ? checked : profile.capabilities.hasModelList,
    hasContextWindow: key === 'hasContextWindow' ? checked : profile.capabilities.hasContextWindow,
    hasUsage: key === 'hasUsage' ? checked : profile.capabilities.hasUsage,
    hasToolCall: key === 'hasToolCall' ? checked : profile.capabilities.hasToolCall,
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
            host only — for example <code>http://localhost:1234</code> targets <code>/v1/models</code>.
            Do not include <code>/v1</code> yourself.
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
      </section>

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
      </div>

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

      <div className="profile-editor__actions">
        <button type="submit" disabled={saving}>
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
