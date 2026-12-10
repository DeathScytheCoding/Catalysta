// Root component for the Catalysta sprint-1 demo.
//
// The frontend is a pure view layer that talks to the Rust core through the
// Tauri adapter; business logic lives in the Rust core. See
// docs/MASTER-SPEC.md §3 for the architecture.
//
// This demo wires the core command/event contract end to end:
//   * invoke("record", { text }) sends a Command into the core; the core
//     appends a persisted Event and returns its sequence id.
//   * listen("demo-event", ...) receives the Event the core emits back.
// No business logic lives here — the view only renders payloads.
import { useCallback, useEffect, useState } from 'react';
import { type Event, listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import ProviderSettings from './components/ProviderSettings';
import Chat from './components/Chat';

const DEMO_EVENT_NAME = 'demo-event';

/** Shape of a core Event as it crosses the IPC boundary (camelCase JSON). */
interface DemoEvent {
  id: number;
  kind: string;
  payload: Record<string, unknown>;
  createdAt: number;
}

type Tab = 'demo' | 'settings' | 'chat';

function App(): JSX.Element {
  const [tab, setTab] = useState<Tab>('demo');
  const [text, setText] = useState('');
  const [log, setLog] = useState<DemoEvent[]>([]);

  // Register the one-way event listener once for the lifetime of the app.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    const unlistenPromise = listen<DemoEvent>(DEMO_EVENT_NAME, (event: Event<DemoEvent>) => {
      setLog((prev) => [...prev, event.payload as DemoEvent]);
    });
    unlistenPromise.then((fn) => {
      unlisten = fn;
    });
    return () => {
      void unlistenPromise;
      if (unlisten) {
        void unlisten();
      }
    };
  }, []);

  const onSubmit = useCallback(async () => {
    const trimmed = text.trim();
    if (trimmed === '') {
      return;
    }
    await invoke<number>('record', { text: trimmed });
    setText('');
  }, [text]);

  return (
    <main className="app">
      <h1>Catalysta</h1>
      <nav className="tabs" aria-label="app sections">
        <button
          type="button"
          className={tab === 'demo' ? 'tab tab--active' : 'tab'}
          onClick={() => setTab('demo')}
          aria-selected={tab === 'demo'}
          role="tab"
        >
          Event log
        </button>
        <button
          type="button"
          className={tab === 'settings' ? 'tab tab--active' : 'tab'}
          onClick={() => setTab('settings')}
          aria-selected={tab === 'settings'}
          role="tab"
        >
          Provider settings
        </button>
        <button
          type="button"
          className={tab === 'chat' ? 'tab tab--active' : 'tab'}
          onClick={() => setTab('chat')}
          aria-selected={tab === 'chat'}
          role="tab"
        >
          Chat
        </button>
      </nav>

      <div className={tab === 'chat' ? 'app__panel app__panel--chat' : 'app__panel'}>
        {tab === 'demo' ? (
          <>
            <p className="hint">
              Type a note, record it, and watch the core append a persisted event.
            </p>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                void onSubmit();
              }}
            >
              <input
                aria-label="note text"
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder="A note for the event log..."
              />
              <button type="submit">Record</button>
            </form>
            <ol className="event-log">
              {log.map((event, index) => (
                <li key={`${event.id ?? index}-${index}`}>
                  <code>
                    #{event.id ?? index} {event.kind} — {JSON.stringify(event.payload)}
                  </code>
                </li>
              ))}
            </ol>
          </>
        ) : tab === 'chat' ? (
          <Chat />
        ) : (
          <ProviderSettings />
        )}
      </div>
    </main>
  );
}

export default App;
