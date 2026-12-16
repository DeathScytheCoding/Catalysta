import { useEffect, useRef, useState } from 'react';
import SafeMarkdown from './SafeMarkdown';

/**
 * The line under a message that is still being written (D-053): a pulsing dot
 * and what is happening. Per-message timestamps go on this line later (PB-065),
 * and rotating loading messages replace the fixed words (PB-066).
 */
export function LiveLine({ label }: { label: string }): JSX.Element {
  return (
    <div className="chat__meta">
      <span className="chat__live">{label}</span>
    </div>
  );
}

/**
 * Reveals `text` progressively, like a terminal agent typing its reply.
 *
 * Tokens arrive in bursts, so the revealed length chases the received length at
 * a rate proportional to the backlog: smooth when the stream is slow, quick to
 * catch up when it is fast. It keeps typing after the stream ends until it has
 * shown everything, and shows the live line under the reply while it is still
 * working (unless `liveLabel` is null, for example while the model only thinks).
 */
function Typewriter({
  text,
  streaming,
  liveLabel,
  onProgress,
}: {
  text: string;
  streaming: boolean;
  liveLabel: string | null;
  onProgress: () => void;
}): JSX.Element {
  const [shown, setShown] = useState(0);
  const shownRef = useRef(0);
  const textRef = useRef(text);
  textRef.current = text;

  useEffect(() => {
    let frame = 0;
    const tick = () => {
      const target = textRef.current.length;
      if (shownRef.current > target) {
        shownRef.current = target;
      }
      const backlog = target - shownRef.current;
      if (backlog > 0) {
        shownRef.current += Math.max(1, Math.ceil(backlog * 0.08));
        setShown(shownRef.current);
        onProgress();
      }
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [onProgress]);

  const done = shown >= text.length;
  return (
    <>
      <SafeMarkdown text={text.slice(0, shown)} />
      {(streaming || !done) && liveLabel !== null && <LiveLine label={liveLabel} />}
    </>
  );
}

export default Typewriter;
