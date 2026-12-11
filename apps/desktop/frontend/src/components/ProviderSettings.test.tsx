import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import ProviderSettings from './ProviderSettings';
import type { ProviderProfile } from '../settings';

const listProfilesMock = vi.fn();
const loadAppSettingsMock = vi.fn();
const saveProfileMock = vi.fn();
const deleteProfileMock = vi.fn();
const saveAppSettingsMock = vi.fn();
const setProfileKeyMock = vi.fn().mockResolvedValue(undefined);

// Controlled by the test via the module-level `validationMessage` variable.
let validationMessage = '';

vi.mock('../settings', () => ({
  DEFAULT_SAFETY_MARGIN_PERCENT: 10,
  DEFAULT_UNCALIBRATED_MARGIN_PERCENT: 25,
  listProfiles: (...args: unknown[]) => listProfilesMock(...args),
  loadAppSettings: (...args: unknown[]) => loadAppSettingsMock(...args),
  saveProfile: (...args: unknown[]) => saveProfileMock(...args),
  deleteProfile: (...args: unknown[]) => deleteProfileMock(...args),
  saveAppSettings: (...args: unknown[]) => saveAppSettingsMock(...args),
  setProfileKey: (...args: unknown[]) => setProfileKeyMock(...args),
  profileHasKey: () => Promise.resolve(false),
  profileWarnings: () => Promise.resolve([]),
  createEmptyProfile: (id: string) => ({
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
      responseStartTimeoutMs: 300_000,
      thinkingEnabled: true,
      reasoningLevel: 'medium',
      uncalibratedMarginPercent: 25,
      safetyMarginPercent: 10,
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
  }),
  validateProfile: () => validationMessage,
}));

const emptyProfile = (): ProviderProfile => ({
  id: 'p1',
  name: 'Local OpenAI',
  apiStyle: 'open_ai_compatible',
  baseUrl: 'http://localhost:1234',
  credentialReference: '',
  model: {
    modelId: 'gpt-4o',
    contextWindow: null,
    contextWindowSource: 'user_configured',
    maxOutputTokens: null,
    requestTimeoutMs: 30_000,
    responseStartTimeoutMs: 300_000,
    thinkingEnabled: true,
    reasoningLevel: 'medium',
    uncalibratedMarginPercent: 25,
    safetyMarginPercent: 10,
  },
  capabilities: {
    hasModelList: true,
    hasContextWindow: false,
    hasUsage: true,
    hasToolCall: false,
    canThink: null,
    canThinkSource: 'user_configured',
    canThinkDetectedAt: null,
    hasReasoningLevels: false,
  },
});

describe('ProviderSettings', () => {
  beforeEach(() => {
    validationMessage = '';
    listProfilesMock.mockReset();
    loadAppSettingsMock.mockReset();
    saveProfileMock.mockReset();
    deleteProfileMock.mockReset();
    saveAppSettingsMock.mockReset();
    listProfilesMock.mockResolvedValue([]);
    loadAppSettingsMock.mockResolvedValue({ selectedProviderId: '' });
    saveProfileMock.mockResolvedValue(undefined);
    deleteProfileMock.mockResolvedValue(undefined);
    saveAppSettingsMock.mockResolvedValue(undefined);
  });

  it('loads profiles and app settings on mount', async () => {
    render(<ProviderSettings />);
    await waitFor(() => {
      expect(listProfilesMock).toHaveBeenCalledTimes(1);
      expect(loadAppSettingsMock).toHaveBeenCalledTimes(1);
    });
  });

  it('shows the empty state when there are no profiles', async () => {
    render(<ProviderSettings />);
    await waitFor(() => {
      expect(
        screen.getByText('No provider profiles yet. Create one to connect.'),
      ).toBeInTheDocument();
    });
  });

  it('creates, edits, and saves a profile', async () => {
    render(<ProviderSettings />);
    await waitFor(() => {
      expect(
        screen.getByText('No provider profiles yet. Create one to connect.'),
      ).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole('button', { name: 'New profile' }));

    fireEvent.change(screen.getByLabelText('profile name'), {
      target: { value: 'Local OpenAI' },
    });
    fireEvent.change(screen.getByLabelText('provider base URL'), {
      target: { value: 'http://localhost:1234' },
    });
    fireEvent.change(screen.getByLabelText('model id'), {
      target: { value: 'gpt-4o' },
    });

    fireEvent.submit(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() => {
      expect(saveProfileMock).toHaveBeenCalledTimes(1);
    });

    const [saved] = saveProfileMock.mock.calls[0] as [ProviderProfile];
    expect(saved.baseUrl).toBe('http://localhost:1234');
    expect(saved.model.modelId).toBe('gpt-4o');
    expect(saved.name).toBe('Local OpenAI');
  });

  it('shows both margins as 0-100 sliders with their defaults and saves changes', async () => {
    render(<ProviderSettings />);
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'New profile' })).toBeInTheDocument();
    });
    fireEvent.click(screen.getByRole('button', { name: 'New profile' }));

    const safety = screen.getByRole('slider', { name: 'Context safety margin before compaction' });
    const allowance = screen.getByRole('slider', {
      name: 'Token estimate allowance before calibration',
    });
    for (const slider of [safety, allowance]) {
      expect(slider).toHaveAttribute('min', '0');
      expect(slider).toHaveAttribute('max', '100');
    }
    expect(safety).toHaveValue('10');
    expect(allowance).toHaveValue('25');
    expect(screen.getByText('10%')).toBeInTheDocument();

    fireEvent.change(safety, { target: { value: '20' } });
    fireEvent.change(allowance, { target: { value: '40' } });
    expect(screen.getByText('20%')).toBeInTheDocument();
    fireEvent.submit(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() => expect(saveProfileMock).toHaveBeenCalledTimes(1));
    const [saved] = saveProfileMock.mock.calls[0] as [ProviderProfile];
    expect(saved.model.safetyMarginPercent).toBe(20);
    expect(saved.model.uncalibratedMarginPercent).toBe(40);
  });

  it('edits the response start timeout in seconds and saves it in milliseconds', async () => {
    render(<ProviderSettings />);
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'New profile' })).toBeInTheDocument();
    });
    fireEvent.click(screen.getByRole('button', { name: 'New profile' }));

    const start = screen.getByLabelText('response start timeout seconds');
    expect(start).toHaveValue(300);
    fireEvent.change(start, { target: { value: '600' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() => expect(saveProfileMock).toHaveBeenCalledTimes(1));
    const [saved] = saveProfileMock.mock.calls[0] as [ProviderProfile];
    expect(saved.model.responseStartTimeoutMs).toBe(600_000);
  });

  it('sets the thinking capabilities and can return to automatic detection', async () => {
    render(<ProviderSettings />);
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'New profile' })).toBeInTheDocument();
    });
    fireEvent.click(screen.getByRole('button', { name: 'New profile' }));

    const canThink = screen.getByLabelText('Can think') as HTMLInputElement;
    expect(canThink.indeterminate).toBe(true);
    expect(screen.getByText(/Not known yet/)).toBeInTheDocument();
    expect(screen.getByLabelText('Has reasoning levels')).not.toBeChecked();

    fireEvent.click(canThink);
    expect(canThink).toBeChecked();
    expect(canThink.indeterminate).toBe(false);
    expect(screen.getByText(/Set by you/)).toBeInTheDocument();
    fireEvent.click(screen.getByLabelText('Has reasoning levels'));
    fireEvent.submit(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(saveProfileMock).toHaveBeenCalledTimes(1));
    const [saved] = saveProfileMock.mock.calls[0] as [ProviderProfile];
    expect(saved.capabilities.canThink).toBe(true);
    expect(saved.capabilities.canThinkSource).toBe('user_configured');
    expect(saved.capabilities.hasReasoningLevels).toBe(true);
  });

  it('describes a detected thinking capability and resets it', async () => {
    const detected = emptyProfile();
    detected.capabilities = {
      ...detected.capabilities,
      canThink: true,
      canThinkSource: 'discovered',
      canThinkDetectedAt: Date.UTC(2026, 11, 11, 12),
    };
    listProfilesMock.mockResolvedValue([detected]);
    render(<ProviderSettings />);
    fireEvent.click(await screen.findByRole('button', { name: 'Edit' }));
    expect(screen.getByText(/Detected from a reply on/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Detect automatically' }));
    expect((screen.getByLabelText('Can think') as HTMLInputElement).indeterminate).toBe(true);
  });

  it('rejects saving a profile without a base URL', async () => {
    validationMessage = 'base URL is required';

    render(<ProviderSettings />);
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'New profile' })).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole('button', { name: 'New profile' }));
    fireEvent.change(screen.getByLabelText('model id'), {
      target: { value: 'gpt-4o' },
    });

    fireEvent.submit(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() => {
      expect(screen.getByRole('alert')).toHaveTextContent('base URL is required');
    });
    expect(saveProfileMock).not.toHaveBeenCalled();
  });

  it('deletes a profile', async () => {
    listProfilesMock.mockResolvedValue([emptyProfile()]);
    render(<ProviderSettings />);
    await waitFor(() => {
      expect(screen.getByText('Local OpenAI')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Delete' }));

    await waitFor(() => {
      expect(deleteProfileMock).toHaveBeenCalledWith('p1');
    });
  });

  it('selects a provider via app settings', async () => {
    listProfilesMock.mockResolvedValue([emptyProfile()]);
    loadAppSettingsMock.mockResolvedValue({ selectedProviderId: '' });
    render(<ProviderSettings />);
    await waitFor(() => {
      expect(screen.getByText('Local OpenAI')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole('radio'));

    await waitFor(() => {
      expect(saveAppSettingsMock).toHaveBeenCalledWith({ selectedProviderId: 'p1' });
    });
  });
});
