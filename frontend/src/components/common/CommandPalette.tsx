import React, { useEffect, useMemo, useRef, useState } from 'react';
import { ArrowRight, CornerDownLeft, Search, X } from 'lucide-react';

export interface CommandItem {
  id: string;
  label: string;
  category: string;
  hint?: string;
  shortcut?: string;
  keywords?: string;
  icon?: React.ReactNode;
  run: () => void;
}

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  items: CommandItem[];
  onSubmitQuery?: (query: string) => void;
  placeholder?: string;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({
  open,
  onClose,
  items,
  onSubmitQuery,
  placeholder = 'Type a command or search your library...',
}) => {
  const [query, setQuery] = useState('');
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    setQuery('');
    setActiveIndex(0);
    const focusTimer = window.setTimeout(() => inputRef.current?.focus(), 30);
    return () => window.clearTimeout(focusTimer);
  }, [open]);

  const results = useMemo<CommandItem[]>(() => {
    const needle = query.trim().toLowerCase();
    const matched = items.filter((item) => {
      if (!needle) return true;
      const haystack = `${item.label} ${item.keywords || ''} ${item.category}`.toLowerCase();
      return haystack.includes(needle);
    });

    if (needle && onSubmitQuery) {
      const searchItem: CommandItem = {
        id: '__search__',
        label: `Search library for "${query.trim()}"`,
        category: 'Quick search',
        hint: 'Runs a full local search',
        keywords: query,
        icon: <Search size={15} />,
        run: () => onSubmitQuery(query.trim()),
      };
      return [searchItem, ...matched];
    }

    return matched;
  }, [items, onSubmitQuery, query]);

  useEffect(() => {
    setActiveIndex((prev) => {
      if (results.length === 0) return 0;
      return Math.min(prev, results.length - 1);
    });
  }, [results.length]);

  useEffect(() => {
    if (!open) return;
    const active = listRef.current?.querySelector<HTMLElement>(`[data-cmd-index="${activeIndex}"]`);
    active?.scrollIntoView({ block: 'nearest' });
  }, [activeIndex, open]);

  if (!open) return null;

  const runItem = (item: CommandItem) => {
    onClose();
    item.run();
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (results.length > 0) setActiveIndex((prev) => (prev + 1) % results.length);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (results.length > 0) setActiveIndex((prev) => (prev - 1 + results.length) % results.length);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const active = results[activeIndex];
      if (active) runItem(active);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    }
  };

  let lastCategory = '';

  return (
    <div
      className="fx-overlay"
      role="presentation"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="fx-command-panel"
        role="dialog"
        aria-modal="true"
        aria-label="Command palette"
      >
        <div className="fx-command-input-row">
          <Search size={17} className="fx-command-search-icon" aria-hidden="true" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setActiveIndex(0);
            }}
            onKeyDown={handleKeyDown}
            placeholder={placeholder}
            aria-label="Search commands and files"
            autoComplete="off"
            spellCheck={false}
          />
          <button type="button" className="fx-kbd-btn" onClick={onClose} title="Close (Esc)">
            <X size={14} />
          </button>
        </div>

        <div className="fx-command-list" ref={listRef} role="listbox" aria-label="Command results">
          {results.length === 0 ? (
            <div className="fx-command-empty">
              <span>
                <Search size={18} />
              </span>
              <strong>No matching commands</strong>
              <p>Try a file name, a view, or an action.</p>
            </div>
          ) : (
            results.map((item, index) => {
              const showCategory = item.category !== lastCategory;
              lastCategory = item.category;
              const isActive = index === activeIndex;
              return (
                <React.Fragment key={item.id}>
                  {showCategory && <div className="fx-command-group">{item.category}</div>}
                  <button
                    type="button"
                    role="option"
                    aria-selected={isActive}
                    data-cmd-index={index}
                    className={`fx-command-item ${isActive ? 'active' : ''}`}
                    onMouseEnter={() => setActiveIndex(index)}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => runItem(item)}
                  >
                    <span className="fx-command-item-icon">{item.icon || <Search size={15} />}</span>
                    <span className="fx-command-item-copy">
                      <strong>{item.label}</strong>
                      {item.hint && <small>{item.hint}</small>}
                    </span>
                    {item.shortcut ? (
                      <kbd className="fx-command-shortcut">{item.shortcut}</kbd>
                    ) : (
                      <ArrowRight size={13} className="fx-command-arrow" aria-hidden="true" />
                    )}
                  </button>
                </React.Fragment>
              );
            })
          )}
        </div>

        <div className="fx-command-footer">
          <span>
            <kbd>↑</kbd>
            <kbd>↓</kbd>
            navigate
          </span>
          <span>
            <kbd>
              <CornerDownLeft size={10} />
            </kbd>
            open
          </span>
          <span>
            <kbd>esc</kbd>
            close
          </span>
          <span className="fx-command-brand">IntelliFile command</span>
        </div>
      </div>
    </div>
  );
};
