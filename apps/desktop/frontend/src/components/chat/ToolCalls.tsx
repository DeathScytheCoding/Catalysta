import type { ToolEntry } from '../../settings';
import { hiddenNotice, revealHidden } from './unicode';

/** The shown part of a call: its path or command, if it has one. */
function target(args: string): string {
  try {
    const parsed = JSON.parse(args) as Record<string, unknown>;
    for (const key of ['pattern', 'command', 'path', 'handle']) {
      const value = parsed[key];
      if (typeof value === 'string') {
        return value.length > 80 ? `${value.slice(0, 79)}…` : value;
      }
    }
  } catch {
    // Arguments that are not JSON are shown in full below.
  }
  return '';
}

/** Collapsible tool calls and their results (CH-1), output shown safely. */
function ToolCalls({ tools }: { tools: ToolEntry[] }): JSX.Element {
  return (
    <ul className="chat__tools" aria-label="Tool calls">
      {tools.map((tool) => {
        const result = tool.result === undefined ? null : revealHidden(tool.result);
        const args = revealHidden(tool.args);
        const status = tool.result === undefined ? 'no result' : tool.failed ? 'failed' : 'done';
        return (
          <li key={tool.id} className={`chat__tool chat__tool--${status.replace(' ', '-')}`}>
            <details>
              <summary>
                <span className="chat__tool__name">{tool.name}</span>{' '}
                <span className="chat__tool__target">{revealHidden(target(tool.args)).text}</span>{' '}
                <span className="chat__tool__status">{status}</span>
              </summary>
              <div className="chat__tool__body">
                <div className="chat__tool__label">Arguments</div>
                <pre>{args.text}</pre>
                {result && (
                  <>
                    <div className="chat__tool__label">Result</div>
                    {result.hidden + args.hidden > 0 && (
                      <p className="chat__hidden-notice" role="note">
                        {hiddenNotice(result.hidden + args.hidden)}
                      </p>
                    )}
                    <pre>{result.text}</pre>
                  </>
                )}
              </div>
            </details>
          </li>
        );
      })}
    </ul>
  );
}

export default ToolCalls;
