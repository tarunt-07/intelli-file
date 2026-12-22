import React, { useEffect } from 'react';
import { Command, Keyboard, Shield, X } from 'lucide-react';

interface KeyboardShortcutsProps {
  open: boolean;
  onClose: () => void;
}

const shortcutGroups: Array<{
  title: string;
  icon: React.ReactNode;
  rows: Array<{ keys: string[]; label: string }>;
}> = [
  {
    title: 'Workspace',
    icon: <Command size={14} />,
    rows: [
      { keys: ['Ctrl', 'K'], label: 'Open the command palette' },
      { keys: ['?'], label: 'Show this shortcut sheet' },
      { keys: ['Ctrl', 'N'], label: 'Index a local folder' },
      { keys: ['Esc'], label: 'Close overlay, preview, or dialog' },
    ],
  },
  {
    title: 'Command palette',
    icon: <Keyboard size={14} />,
    rows: [
      { keys: ['↑', '↓'], label: 'Move through results' },
      { keys: ['Enter'], label: 'Run the highlighted command' },
      { keys: ['Esc'], label: 'Close the palette' },
    ],
  },
  {
    title: 'Privacy',
    icon: <Shield size={14} />,
    rows: [{ keys: ['Ctrl', 'Shift', 'L'], label: 'Lock or unlock privacy mode' }],
  },
];

export const KeyboardShortcuts: React.FC<KeyboardShortcutsProps> = ({ open, onClose }) => {
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      className="fx-overlay"
      role="presentation"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="fx-shortcuts-panel"
        role="dialog"
        aria-modal="true"
        aria-label="Keyboard shortcuts"
      >
        <div className="fx-shortcuts-head">
          <div>
            <span className="fx-shortcuts-eyebrow">Move faster</span>
            <h2>Keyboard shortcuts</h2>
          </div>
          <button type="button" className="fx-kbd-btn" onClick={onClose} title="Close (Esc)">
            <X size={15} />
          </button>
        </div>

        <div className="fx-shortcuts-body">
          {shortcutGroups.map((group) => (
            <section key={group.title} className="fx-shortcuts-group">
              <h3>
                {group.icon}
                {group.title}
              </h3>
              <div className="fx-shortcuts-rows">
                {group.rows.map((row) => (
                  <div key={row.label} className="fx-shortcuts-row">
                    <span>{row.label}</span>
                    <span className="fx-shortcuts-keys">
                      {row.keys.map((key) => (
                        <kbd key={key}>{key}</kbd>
                      ))}
                    </span>
                  </div>
                ))}
              </div>
            </section>
          ))}
        </div>

        <div className="fx-shortcuts-foot">
          <span>On macOS, use ⌘ instead of Ctrl.</span>
          <button type="button" onClick={onClose}>
            Got it
          </button>
        </div>
      </div>
    </div>
  );
};
