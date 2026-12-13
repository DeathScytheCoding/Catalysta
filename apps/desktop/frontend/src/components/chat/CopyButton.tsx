import { useEffect, useState } from 'react';
import { CopyIcon } from '../icons';

/**
 * Copy `text` to the clipboard as-is: the reply's raw markdown, so symbols such
 * as `**` and `#` are kept. Falls back to a hidden text area and the copy
 * command where the async clipboard API is unavailable.
 */
async function copyText(text: string): Promise<void> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return;
    }
  } catch {
    // Fall through to the fallback below.
  }
  const area = document.createElement('textarea');
  area.value = text;
  area.setAttribute('readonly', '');
  area.style.position = 'fixed';
  area.style.opacity = '0';
  document.body.appendChild(area);
  area.select();
  const ok = document.execCommand('copy');
  document.body.removeChild(area);
  if (!ok) {
    throw new Error('copy failed');
  }
}

/** A small button under a reply that copies its raw markdown. */
function CopyButton({ text }: { text: string }): JSX.Element {
  const [state, setState] = useState<'idle' | 'copied' | 'failed'>('idle');
  useEffect(() => {
    if (state === 'idle') {
      return;
    }
    const timer = setTimeout(() => setState('idle'), 1500);
    return () => clearTimeout(timer);
  }, [state]);
  return (
    <div className="chat__meta chat__reply-actions">
      <button
        type="button"
        className="chat__copy"
        title="Copy the reply as plain text, with its markdown"
        onClick={() => {
          copyText(text)
            .then(() => setState('copied'))
            .catch(() => setState('failed'));
        }}
      >
        <CopyIcon size={14} />
        {state === 'copied' ? 'Copied' : state === 'failed' ? 'Copy failed' : 'Copy'}
      </button>
    </div>
  );
}

export default CopyButton;
