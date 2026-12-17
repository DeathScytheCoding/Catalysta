import { useState } from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { openLink } from '../../settings';
import { hiddenNotice, revealHidden } from './unicode';

/** A link: shows its destination, opens only after a click and a confirm. */
function SafeLink({ href, children }: { href?: string; children: React.ReactNode }): JSX.Element {
  const [confirming, setConfirming] = useState(false);
  const [error, setError] = useState<string | null>(null);
  if (!href) {
    return <span className="chat__link">{children}</span>;
  }
  const shown = revealHidden(href).text;
  return (
    <span className="chat__link-wrap">
      <button
        type="button"
        className="chat__link"
        title={shown}
        onClick={() => {
          setError(null);
          setConfirming(true);
        }}
      >
        {children}
      </button>
      <span className="chat__link__url"> ({shown})</span>
      {confirming && (
        <span className="chat__link__confirm" role="alertdialog" aria-label="Open link">
          Open <code>{shown}</code> in your browser?{' '}
          <button
            type="button"
            className="button button--small"
            onClick={() => {
              setConfirming(false);
              openLink(href).catch((e: unknown) => setError(String(e)));
            }}
          >
            Open
          </button>{' '}
          <button
            type="button"
            className="button button--small"
            onClick={() => setConfirming(false)}
          >
            Cancel
          </button>
        </span>
      )}
      {error && (
        <span className="chat__link__error" role="alert">
          {' '}
          {error}
        </span>
      )}
    </span>
  );
}

/**
 * Markdown for chat replies, rendered safely (PI-8, PB-053).
 *
 * Raw HTML is dropped, images never load (remote resources are blocked), links
 * show their destination and open in the browser only after a click and a
 * confirm (and only `http`, `https`, and `mailto`, checked again by the core),
 * and hidden Unicode characters are made visible and flagged.
 */
function SafeMarkdown({ text }: { text: string }): JSX.Element {
  const { text: shown, hidden } = revealHidden(text);
  return (
    <div className="chat__markdown">
      {hidden > 0 && (
        <p className="chat__hidden-notice" role="note">
          {hiddenNotice(hidden)}
        </p>
      )}
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        skipHtml
        components={{
          img: ({ alt }) => <span className="chat__blocked">[image{alt ? `: ${alt}` : ''}]</span>,
          a: ({ href, children }) => <SafeLink href={href}>{children}</SafeLink>,
        }}
      >
        {shown}
      </ReactMarkdown>
    </div>
  );
}

export default SafeMarkdown;
