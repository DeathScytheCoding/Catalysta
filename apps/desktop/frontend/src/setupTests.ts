// Test setup for the Catalysta frontend.
//
// Imports DOM matchers for Vitest + jsdom so tests can assert on rendered
// markup. See vite.config.ts for the jsdom environment configuration.
import '@testing-library/jest-dom';

// Tauri IPC has no real backend in the jsdom test environment. Mock the two
// entry points used by the demo so component tests don't throw on
// `transformCallback` / `registerListener`, which require a native host.
import { vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn().mockResolvedValue(0),
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn().mockResolvedValue(vi.fn()),
}));
