import React, { useMemo, useState } from 'react';
import { ChevronDown, MessageSquare, Plus, Search, Trash2 } from 'lucide-react';
import type { Session } from '../store/useWiggleStore';

interface Props {
  sessions: Session[];
  activeSessionId: string;
  onSelectSession: (id: string) => void;
  onNewSession: () => void;
  onDeleteSession: (id: string) => void;
  /** Modern layout's workspace row and "New chat / New project" block. */
  actions?: React.ReactNode;
}

/**
 * Left column: sessions only. Files, Terminal, Preview and Context live in the
 * right-hand panel (components/SidePanel.tsx) in both appearances.
 */
export const Sidebar: React.FC<Props> = ({
  sessions,
  activeSessionId,
  onSelectSession,
  onNewSession,
  onDeleteSession,
  actions,
}) => {
  const [query, setQuery] = useState('');
  const [sessionsOpen, setSessionsOpen] = useState(true);

  const needle = query.trim().toLowerCase();
  const filteredSessions = useMemo(() => {
    if (!needle) return sessions;
    return sessions.filter((session) => session.name.toLowerCase().includes(needle));
  }, [sessions, needle]);

  return (
    <aside className="wg-sidebar" aria-label="Sessions">
      <div className="wg-sidebar-head">
        <span className="wg-sidebar-title">Workbench</span>
        <button className="wg-sidebar-action" title="New session" aria-label="New session" onClick={onNewSession}>
          <Plus size={14} />
        </button>
      </div>

      {actions}

      <div className="wg-search-wrap">
        <Search size={12} className="wg-search-icon" aria-hidden />
        <input
          className="wg-search"
          placeholder="Search sessions"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          aria-label="Search sessions"
        />
      </div>

      <div className="wg-sidebar-scroll">
        <div className="wg-group">
          {needle ? (
            <div className="wg-group-head" style={{ cursor: 'default' }}>
              <span>Matches</span>
              <span className="wg-group-count">{filteredSessions.length}</span>
            </div>
          ) : (
            <button
              className="wg-group-head"
              onClick={() => setSessionsOpen((value) => !value)}
              aria-expanded={sessionsOpen}
            >
              <ChevronDown
                size={11}
                className={`wg-group-caret ${sessionsOpen ? '' : 'is-collapsed'}`}
                aria-hidden
              />
              <span>Sessions</span>
              <span className="wg-group-count">{sessions.length}</span>
            </button>
          )}

          {(needle || sessionsOpen) &&
            filteredSessions.map((session) => (
              <div
                key={session.id}
                className={`wg-item ${session.id === activeSessionId ? 'is-active' : ''}`}
                role="button"
                tabIndex={0}
                onClick={() => onSelectSession(session.id)}
                onKeyDown={(event) => {
                  if (event.key === 'Enter' || event.key === ' ') {
                    event.preventDefault();
                    onSelectSession(session.id);
                  }
                }}
                title={session.name}
              >
                <MessageSquare size={12} className="wg-item-icon" aria-hidden />
                <span className="wg-item-label">{session.name}</span>
                <span className="wg-item-meta">{session.messages.length}</span>
                {sessions.length > 1 && (
                  <button
                    className="wg-item-kill"
                    title="Delete session"
                    aria-label={`Delete ${session.name}`}
                    onClick={(event) => {
                      event.stopPropagation();
                      onDeleteSession(session.id);
                    }}
                  >
                    <Trash2 size={11} />
                  </button>
                )}
              </div>
            ))}
          {filteredSessions.length === 0 && (
            <div className="wg-empty">Nothing matches “{query.trim()}”.</div>
          )}
        </div>
      </div>
    </aside>
  );
};
