import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';

/**
 * Markdown for chat replies, rendered safely (PI-8, minimal form).
 *
 * Raw HTML is dropped, images never load (remote resources are blocked), and
 * links are shown as text with their destination instead of being clickable, so
 * a reply cannot navigate the app or fetch anything. The full safe-rendering
 * work (Unicode-trick flagging, opening links on click) is PB-053.
 */
function SafeMarkdown({ text }: { text: string }): JSX.Element {
  return (
    <div className="chat__markdown">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        skipHtml
        components={{
          img: ({ alt }) => <span className="chat__blocked">[image{alt ? `: ${alt}` : ''}]</span>,
          a: ({ href, children }) => (
            <span className="chat__link" title={href}>
              {children}
              {href ? <span className="chat__link__url"> ({href})</span> : null}
            </span>
          ),
        }}
      >
        {text}
      </ReactMarkdown>
    </div>
  );
}

export default SafeMarkdown;
