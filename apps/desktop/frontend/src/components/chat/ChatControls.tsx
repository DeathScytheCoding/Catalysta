import {
  REASONING_LEVELS,
  reasoningTokens,
  type ProviderProfile,
  type ReasoningLevel,
} from '../../settings';
import { LightbulbIcon, PlusIcon } from '../icons';

interface ChatControlsProps {
  profiles: ProviderProfile[];
  selectedProfileId: string;
  selectedProfile: ProviderProfile | null;
  busy: boolean;
  onSelectProfile: (id: string) => void;
  onModelChange: (patch: Partial<ProviderProfile['model']>) => void;
  onNewConversation: () => void;
}

/**
 * The model settings for this chat, laid out to read as one line: provider,
 * the thinking switch, and the reasoning level. Controls only appear when they
 * can do something (D-036): the switch unless the model is known not to think,
 * the levels only for models that have them.
 */
function ChatControls({
  profiles,
  selectedProfileId,
  selectedProfile,
  busy,
  onSelectProfile,
  onModelChange,
  onNewConversation,
}: ChatControlsProps): JSX.Element {
  const thinkingOn = selectedProfile?.model.thinkingEnabled ?? true;
  const canThink = selectedProfile?.capabilities.canThink !== false;
  const showLevels = canThink && (selectedProfile?.capabilities.hasReasoningLevels ?? false);

  return (
    <div className="chat__controls">
      <label htmlFor="chat-profile">Provider</label>
      <select
        id="chat-profile"
        className="chat__choice"
        aria-label="provider profile"
        value={selectedProfileId}
        onChange={(e) => onSelectProfile(e.target.value)}
        disabled={busy}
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
          onClick={() => onModelChange({ thinkingEnabled: !thinkingOn })}
          disabled={busy || !selectedProfile}
        >
          <LightbulbIcon size={17} />
          <span aria-hidden="true">Thinking</span>
        </button>
      )}
      {showLevels && (
        <>
          <label htmlFor="chat-reasoning">Reasoning</label>
          <select
            id="chat-reasoning"
            className="chat__choice"
            aria-label="reasoning level"
            value={selectedProfile?.model.reasoningLevel ?? 'medium'}
            onChange={(e) => onModelChange({ reasoningLevel: e.target.value as ReasoningLevel })}
            disabled={busy || !selectedProfile || !thinkingOn}
            title="Sent to the model as reasoning_effort, and keeps this many tokens free in the context window for its thinking"
          >
            {REASONING_LEVELS.map((level) => (
              <option key={level.value} value={level.value}>
                {level.label} (
                {reasoningTokens(
                  level.value,
                  selectedProfile?.model.contextWindow ?? null,
                ).toLocaleString('en-US')}{' '}
                tokens)
              </option>
            ))}
          </select>
        </>
      )}
      <button
        type="button"
        className="button button--quiet button--small chat__new"
        onClick={onNewConversation}
        disabled={busy}
      >
        <PlusIcon size={16} />
        New conversation
      </button>
    </div>
  );
}

export default ChatControls;
