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
      reasoningLevel: 'medium',
      uncalibratedMarginPercent: 25,
    },
    capabilities: {
      hasModelList: false,
      hasContextWindow: false,
      hasUsage: false,
      hasToolCall: false,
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
    reasoningLevel: 'medium',
    uncalibratedMarginPercent: 25,
  },
  capabilities: {
    hasModelList: true,
    hasContextWindow: false,
    hasUsage: true,
    hasToolCall: false,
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

  it('defaults the safety allowance to 25% and saves a changed value', async () => {
    render(<ProviderSettings />);
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'New profile' })).toBeInTheDocument();
    });
    fireEvent.click(screen.getByRole('button', { name: 'New profile' }));

    const allowance = screen.getByLabelText('safety allowance before calibration percent');
    expect(allowance).toHaveValue(25);
    fireEvent.change(allowance, { target: { value: '40' } });
    fireEvent.submit(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() => expect(saveProfileMock).toHaveBeenCalledTimes(1));
    const [saved] = saveProfileMock.mock.calls[0] as [ProviderProfile];
    expect(saved.model.uncalibratedMarginPercent).toBe(40);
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
