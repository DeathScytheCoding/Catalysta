// The app shell (PB-061): a labelled navigation rail and the stage the current
// screen fills. The stage's grid already names the areas the IDE panes of
// Sprints 10 and 11 take (explorer, editor, bottom panel, chat); until then
// they have no size and the screen spans the whole stage.
import type { ReactNode } from 'react';
import { WaveMark } from '../icons';
import './AppShell.css';

export interface RailItem<Id extends string> {
  id: Id;
  label: string;
  icon: ReactNode;
  /** A short tag after the label, such as "dev" for development-only items. */
  tag?: string;
  /** Pinned to the bottom of the rail. */
  bottom?: boolean;
}

interface AppShellProps<Id extends string> {
  items: RailItem<Id>[];
  current: Id;
  onNavigate: (id: Id) => void;
  children: ReactNode;
}

function AppShell<Id extends string>({
  items,
  current,
  onNavigate,
  children,
}: AppShellProps<Id>): JSX.Element {
  const renderItem = (item: RailItem<Id>) => (
    <li key={item.id} className={item.bottom ? 'rail__bottom' : undefined}>
      <button
        type="button"
        className="rail__item"
        aria-current={item.id === current ? 'page' : undefined}
        title={item.label}
        onClick={() => onNavigate(item.id)}
      >
        {item.icon}
        <span className="rail__label">{item.label}</span>
        {item.tag && <span className="rail__tag">{item.tag}</span>}
      </button>
    </li>
  );

  return (
    <div className="shell">
      <nav className="rail" aria-label="Sections">
        <div className="rail__mark">
          <WaveMark />
          <span className="rail__name">Catalysta</span>
        </div>
        <ul className="rail__list">{items.map(renderItem)}</ul>
      </nav>
      <main className="stage">{children}</main>
    </div>
  );
}

export default AppShell;
