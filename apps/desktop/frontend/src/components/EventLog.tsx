// The Sprint 1 event-log demo, shown only in development builds (D-051).
//
// It wires the core command/event contract end to end:
//   * invoke("record", { text }) sends a Command into the core; the core
//     appends a persisted Event and returns its sequence id.
//   * listen("demo-event", ...) receives the Event the core emits back.
// No business logic lives here; the view only renders payloads.
import { useCallback, useEffect, useState } from 'react';
import { type Event, listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import './EventLog.css';

const DEMO_EVENT_NAME = 'demo-event';

/** Shape of a core Event as it crosses the IPC boundary (camelCase JSON). */
interface DemoEvent {
  id: number;
  kind: string;
  payload: Record<string, unknown>;
  createdAt: number;
}

function EventLog(): JSX.Element {
  const [text, setText] = useState('');
  const [log, setLog] = useState<DemoEvent[]>([]);

  // Register the one-way event listener once for the lifetime of the panel.
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen<DemoEvent>(DEMO_EVENT_NAME, (event: Event<DemoEvent>) => {
      setLog((prev) => [...prev, event.payload as DemoEvent]);
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlisten = fn;
      }
    });
    return () => {
      disposed = true;
      unlisten?.();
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
    <section className="event-log">
      <h2>Event log</h2>
      <p className="event-log__hint">
        Development builds only. Type a note, record it, and watch the core append a persisted
        event.
      </p>
      <form
        className="event-log__form"
        onSubmit={(e) => {
          e.preventDefault();
          void onSubmit();
        }}
      >
        <input
          aria-label="note text"
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="A note for the event log"
        />
        <button type="submit" className="button button--primary">
          Record
        </button>
      </form>
      <ol className="event-log__list">
        {log.map((event, index) => (
          <li key={`${event.id ?? index}-${index}`}>
            <code>
              #{event.id ?? index} {event.kind} — {JSON.stringify(event.payload)}
            </code>
          </li>
        ))}
      </ol>
    </section>
  );
}

export default EventLog;
