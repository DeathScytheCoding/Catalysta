import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/react';
import App from './App';

describe('App placeholder', () => {
  it('renders the application marker', () => {
    render(<App />);
    expect(screen.getByText('Catalysta')).toBeInTheDocument();
  });
});
