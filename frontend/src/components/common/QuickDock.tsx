import React from 'react';
import { Command, Keyboard } from 'lucide-react';

interface QuickDockProps {
  onOpenCommand: () => void;
  onOpenShortcuts: () => void;
}

export const QuickDock: React.FC<QuickDockProps> = ({ onOpenCommand, onOpenShortcuts }) => {
  return (
    <div className="fx-dock" role="toolbar" aria-label="Quick actions">
      <button
        type="button"
        className="fx-dock-command"
        onClick={onOpenCommand}
        title="Open command palette (Ctrl+K)"
        aria-label="Open command palette"
      >
        <Command size={14} />
        <span>Command</span>
        <kbd>Ctrl K</kbd>
      </button>
      <button
        type="button"
        className="fx-dock-icon"
        onClick={onOpenShortcuts}
        title="Keyboard shortcuts (?)"
        aria-label="Show keyboard shortcuts"
      >
        <Keyboard size={15} />
      </button>
    </div>
  );
};
