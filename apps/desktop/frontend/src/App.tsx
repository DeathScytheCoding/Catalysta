// Root component: the app shell with its navigation rail and the current screen.
//
// The frontend is a pure view layer that talks to the Rust core through the
// Tauri adapter; business logic lives in the Rust core. See
// docs/MASTER-SPEC.md §3 for the architecture.
import { useState } from 'react';
import AppShell, { type RailItem } from './components/shell/AppShell';
import ProviderSettings from './components/ProviderSettings';
import Chat from './components/Chat';
import EventLog from './components/EventLog';
import { ChatIcon, CodeIcon, SlidersIcon } from './components/icons';

type Screen = 'chat' | 'settings' | 'events';

const SCREENS: RailItem<Screen>[] = [
  { id: 'chat', label: 'Chat', icon: <ChatIcon /> },
  { id: 'settings', label: 'Providers', icon: <SlidersIcon /> },
];

// The Sprint 1 event-log demo is for development builds only (D-051).
if (import.meta.env.DEV) {
  SCREENS.push({ id: 'events', label: 'Event log', icon: <CodeIcon />, tag: 'dev', bottom: true });
}

function App(): JSX.Element {
  const [screen, setScreen] = useState<Screen>('chat');

  return (
    <AppShell items={SCREENS} current={screen} onNavigate={setScreen}>
      <div className="screen">
        {screen === 'chat' ? <Chat /> : screen === 'settings' ? <ProviderSettings /> : <EventLog />}
      </div>
    </AppShell>
  );
}

export default App;
