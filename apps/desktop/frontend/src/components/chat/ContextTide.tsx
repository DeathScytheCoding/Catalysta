import type { ChatUsage, ContextUsage } from '../../settings';

/**
 * The product policy's pressure levels (`CX-6`, `LadderSettings::default()` in
 * the core): utilization of 50, 70, and 85% of the input budget. The core does
 * not send the level yet, so the meter works it out from the same defaults.
 */
const LEVEL_PERCENTS = [50, 70, 85];

/** What each pressure level means for the person, in words. */
const LEVEL_WORDS = [
  'Plenty of room',
  'Filling up',
  'Getting full',
  'Nearly full. The next turn may be compacted.',
];

export function usagePercent(context: ContextUsage): number {
  return context.inputBudget && context.inputBudget > 0
    ? Math.min(100, (context.estimate / context.inputBudget) * 100)
    : 0;
}

export function pressureLevel(context: ContextUsage): number {
  const percent = usagePercent(context);
  return LEVEL_PERCENTS.filter((threshold) => percent >= threshold).length;
}

const fmt = (n: number) => n.toLocaleString('en-US');

/**
 * The context meter's words (Tidewater, D-053): how much room is left, the
 * pressure level, and the numbers. The line itself is `TideLine`, drawn on the
 * composer's top edge.
 */
export function ContextTide({
  context,
  usage,
}: {
  context: ContextUsage;
  usage: ChatUsage | null;
}): JSX.Element {
  const budget = context.inputBudget;
  const level = pressureLevel(context);
  const room =
    budget === null
      ? 'No context window set'
      : budget >= context.estimate
        ? `Room for about ${fmt(budget - context.estimate)} more tokens`
        : `About ${fmt(context.estimate - budget)} tokens over the budget`;
  const numbers =
    budget === null
      ? `~${fmt(context.estimate)} tokens`
      : `~${fmt(context.estimate)} of ${fmt(budget)} input tokens`;
  const last = usage
    ? `Last reply: ${fmt(usage.prompt_tokens)} in, ${fmt(usage.completion_tokens)} out`
    : '';

  return (
    <div className={`tide tide--level-${level}`} aria-label="context usage">
      <span className="tide__room">{room}</span>
      {budget !== null && (
        <span className="tide__level" title={`Pressure level ${level} of 3`}>
          {LEVEL_WORDS[level]}
        </span>
      )}
      <span className="tide__numbers">
        {numbers}
        {last && <span className="tide__last">{last}</span>}
      </span>
    </div>
  );
}

/** The meter's line: fills with how full the context is, coloured by level. */
export function TideLine({ context }: { context: ContextUsage }): JSX.Element {
  const percent = usagePercent(context);
  return (
    <div
      className={`tide__line tide__line--level-${pressureLevel(context)}`}
      role="progressbar"
      aria-label="Context used"
      aria-valuenow={Math.round(percent)}
      aria-valuemin={0}
      aria-valuemax={100}
      style={{ '--tide-fill': `${percent}%` } as React.CSSProperties}
    />
  );
}
