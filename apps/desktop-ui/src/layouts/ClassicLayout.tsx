import React, { useMemo, useState } from 'react';
import {
  ChevronDown,
  Command as CommandIcon,
  Folder,
  MessageSquare,
  PanelLeft,
  PanelRight,
  Plus,
  Search,
  Settings as SettingsIcon,
  Trash2,
} from 'lucide-react';
import { AgentSwarmView } from '../components/AgentSwarmView';
import { ChatWorkbench } from '../components/ChatWorkbench';
import { CodeDiffEditor } from '../components/CodeDiffEditor';
import { SidePanel } from '../components/SidePanel';
import { StatusBar } from '../components/StatusBar';
import { shell } from '../lib/desktopShell';
import type { Session, WiggleStore } from '../store/useWiggleStore';
import { clamp, useResizeDrag, useStoredWidth } from './shared';

interface Props {
  store: WiggleStore;
  nativeChrome: boolean;
}

const SIDE_MIN = 136;
const SIDE_MAX = 640;
const PANEL_MIN = 260;
const PANEL_MAX = 680;

/** Group newest-first sessions into two recency bands. */
function groupSessions(sessions: Session[], grouped: boolean) {
  if (!grouped) return [{ label: '', sessions }];
  if (sessions.length <= 6) return [{ label: 'Recent', sessions }];
  return [
    { label: 'Recent', sessions: sessions.slice(0, 6) },
    { label: 'Earlier', sessions: sessions.slice(6) },
  ];
}

/**
 * Classic appearance: opencode's vertical tab layout.
 *
 * No titlebar and no horizontal tab strip. The left column holds the workspace,
 * search and sessions; the right panel holds Files, Terminal, Preview and
 * Context — the same panel Modern uses. Geometry and states: docs/ui-spec.md.
 */
export const ClassicLayout: React.FC<Props> = ({ store, nativeChrome }) => {
  const [width, setWidth] = useStoredWidth('wg-classic-side-w', 240, SIDE_MIN, SIDE_MAX);
  const [panelWidth, setPanelWidth] = useStoredWidth('wg-classic-panel-w', 360, PANEL_MIN, PANEL_MAX);
  const [open, setOpen] = useState(true);
  const [panelOpen, setPanelOpen] = useState(true);
  const [query, setQuery] = useState('');

  const tabLayout = store.settings?.tabLayout ?? 'vertical';
  const grouped = (store.settings?.sidebarOrganize ?? 'grouped') !== 'list';
  const density = store.settings?.density ?? 'comfortable';

  const sideDrag = useResizeDrag({
    onMove: (delta) => setWidth((current) => clamp(current + delta, SIDE_MIN, SIDE_MAX)),
  });
  // The panel's edge moves left as it grows, so the delta is inverted.
  const panelDrag = useResizeDrag({
    onMove: (delta) => setPanelWidth((current) => clamp(current - delta, PANEL_MIN, PANEL_MAX)),
  });

  const activeFileTab = store.openTabs.find((tab) => tab.path === store.activeFilePath) ?? null;
  const showEditor = Boolean(activeFileTab);
  const knowledge = store.settings?.interfaceLayout === 'knowledge';
  const agentsEnabled = !knowledge && store.settings?.dynamicWorkflows !== false;

  const needle = query.trim().toLowerCase();
  const filtered = useMemo(() => {
    if (!needle) return store.sessions;
    return store.sessions.filter((session) => session.name.toLowerCase().includes(needle));
  }, [store.sessions, needle]);

  const bands = groupSessions(filtered, grouped);

  const openWorkspace = () => {
    if (nativeChrome) shell.changeWorkspace();
    else {
      store.setSettingsSection('System');
      store.setSettingsOpen(true);
    }
  };

  const openSettings = () => store.setSettingsOpen(true);

  return (
    <div className="wg-cls" data-layout={tabLayout} data-density={density}>
      <div className="wg-cls-row">
        {open && tabLayout !== 'horizontal' && (
          <>
            <aside className="wg-cls-side" style={{ width }} aria-label="Sessions">
              <div className="wg-cls-side-head">
                <span className="wg-cls-mark" aria-hidden>
                  TW
                </span>
                <span className="wg-cls-wordmark">Tervixa Wiggle</span>
                <button
                  className="wg-cls-icon"
                  title="New session"
                  aria-label="New session"
                  onClick={() => store.createSession()}
                >
                  <Plus size={14} />
                </button>
              </div>

              <button
                className="wg-cls-workspace"
                onClick={openWorkspace}
                title={store.status?.workspaceRoot || 'Change folder'}
              >
                <Folder size={12} aria-hidden />
                <span className="wg-cls-workspace-name">{store.status?.workspaceName || 'workspace'}</span>
                <ChevronDown size={12} aria-hidden />
              </button>

              <div className="wg-cls-search">
                <Search size={12} aria-hidden />
                <input
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                  placeholder="Search sessions"
                  aria-label="Search sessions"
                  spellCheck={false}
                />
              </div>

              <div className="wg-cls-scroll">
                {tabLayout === 'inbox' ? (
                  <div className="wg-cls-group">
                    <div className="wg-cls-group-head">
                      <span>Inbox</span>
                      <span className="wg-cls-count">{filtered.length}</span>
                    </div>
                    {filtered.map((session) => (
                      <SessionRow
                        key={session.id}
                        session={session}
                        active={session.id === store.activeSession.id}
                        onSelect={() => {
                          store.setActiveSessionId(session.id);
                          store.setActiveFilePath(null);
                        }}
                        onDelete={() => store.deleteSession(session.id)}
                      />
                    ))}
                    {filtered.length === 0 && <div className="wg-cls-empty">No session matches.</div>}
                  </div>
                ) : (
                  <>
                    {bands.map((band) => (
                      <div className="wg-cls-group" key={band.label || 'sessions'}>
                        {band.label && (
                          <div className="wg-cls-group-head">
                            <span>{band.label}</span>
                            <span className="wg-cls-count">{band.sessions.length}</span>
                          </div>
                        )}
                        {band.sessions.map((session) => (
                          <SessionRow
                            key={session.id}
                            session={session}
                            active={session.id === store.activeSession.id}
                            onSelect={() => {
                              store.setActiveSessionId(session.id);
                              store.setActiveFilePath(null);
                            }}
                            onDelete={() => store.deleteSession(session.id)}
                          />
                        ))}
                      </div>
                    ))}
                    {filtered.length === 0 && <div className="wg-cls-empty">No session matches.</div>}
                  </>
                )}
              </div>

              <div className="wg-cls-side-foot">
                <button onClick={openSettings} title="Settings (Ctrl+,)">
                  <SettingsIcon size={13} /> Settings
                </button>
                <button onClick={() => store.setCmdPaletteOpen(true)} title="Command palette (Ctrl+K)">
                  <CommandIcon size={13} /> Search
                </button>
              </div>
            </aside>
            <div
              className={`wg-cls-resize ${sideDrag.dragging ? 'is-dragging' : ''}`}
              role="separator"
              aria-orientation="vertical"
              aria-label="Resize session column"
              onPointerDown={sideDrag.start}
            />
          </>
        )}

        <main className="wg-cls-main">
          <header className="wg-cls-head">
            {(!open || tabLayout === 'horizontal') && (
              <button
                className="wg-cls-icon"
                title="Show sessions"
                aria-label="Show sessions"
                onClick={() => setOpen(true)}
              >
                <PanelLeft size={14} />
              </button>
            )}
            <div className="wg-cls-head-main">
              <span className="wg-cls-title">{store.activeSession.name}</span>
              <span className="wg-cls-meta">{store.status?.gitBranch || 'local'}</span>
              <span className="wg-cls-meta is-strong">
                {store.status?.ready
                  ? `${store.status.provider} · ${store.status.model}`
                  : store.status?.configured
                    ? `${store.status.provider} · key missing`
                    : 'no model configured'}
              </span>
            </div>
            <div className="wg-cls-head-actions">
              <button
                className="wg-cls-icon"
                title={panelOpen ? 'Hide side panel (Ctrl+J)' : 'Show side panel (Ctrl+J)'}
                aria-label="Toggle side panel"
                aria-pressed={panelOpen}
                onClick={() => setPanelOpen((value) => !value)}
              >
                <PanelRight size={14} />
              </button>
              {open && tabLayout !== 'horizontal' && (
                <button
                  className="wg-cls-icon"
                  title="Collapse sessions (Ctrl+B)"
                  aria-label="Collapse sessions"
                  onClick={() => setOpen(false)}
                >
                  <PanelLeft size={14} />
                </button>
              )}
              <button
                className="wg-cls-icon"
                title="New session"
                aria-label="New session"
                onClick={() => store.createSession()}
              >
                <Plus size={14} />
              </button>
              <button className="wg-cls-icon" title="Settings" aria-label="Settings" onClick={openSettings}>
                <SettingsIcon size={14} />
              </button>
            </div>
          </header>

          {tabLayout === 'horizontal' && (
            <div className="wg-cls-sessiontabs" role="tablist" aria-label="Open sessions">
              {store.sessions.slice(0, 12).map((session) => (
                <button
                  key={session.id}
                  role="tab"
                  aria-selected={session.id === store.activeSession.id}
                  className={`wg-cls-sessiontab ${session.id === store.activeSession.id ? 'is-active' : ''}`}
                  onClick={() => store.setActiveSessionId(session.id)}
                  title={session.name}
                >
                  {session.name}
                </button>
              ))}
            </div>
          )}

          <div className="wg-cls-body">
            {showEditor ? (
              <CodeDiffEditor
                tab={activeFileTab!}
                prefs={{
                  wrap: store.settings?.editorWrap !== false,
                  lineNumbers: store.settings?.editorLineNumbers !== false,
                  tabSize: store.settings?.editorTabSize ?? 2,
                  autoSave: Boolean(store.settings?.editorAutoSave),
                  spellCheck: store.settings?.spellcheck !== false,
                }}
                onChange={store.updateFileContent}
                onSave={(path) => void store.saveFile(path)}
                onToggleDiff={store.toggleTabDiff}
                onUndo={() => void store.runUndo()}
                onRedo={() => void store.runRedo()}
              />
            ) : store.centerView === 'agents' && agentsEnabled ? (
              <AgentSwarmView store={store} />
            ) : (
              <ChatWorkbench store={store} />
            )}
          </div>
        </main>

        {panelOpen && (
          <>
            <div
              className={`wg-cls-resize is-panel ${panelDrag.dragging ? 'is-dragging' : ''}`}
              role="separator"
              aria-orientation="vertical"
              aria-label="Resize side panel"
              onPointerDown={panelDrag.start}
            />
            <SidePanel
              store={store}
              className="wg-cls-panel"
              style={{ width: panelWidth }}
              onClose={() => setPanelOpen(false)}
            />
          </>
        )}
      </div>

      <StatusBar
        status={store.status}
        pendingCount={store.pendingSessionIds.length}
        tokenEstimate={store.tokenEstimate}
      />
    </div>
  );
};

const SessionRow: React.FC<{
  session: Session;
  active: boolean;
  onSelect: () => void;
  onDelete: () => void;
}> = ({ session, active, onSelect, onDelete }) => (
  <div
    className={`wg-cls-item ${active ? 'is-active' : ''}`}
    role="button"
    tabIndex={0}
    onClick={onSelect}
    onKeyDown={(event) => {
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        onSelect();
      }
    }}
    title={session.name}
  >
    <span className="wg-cls-avatar" aria-hidden>
      {session.name.trim().charAt(0).toUpperCase() || 'S'}
    </span>
    <span className="wg-cls-item-label">{session.name}</span>
    <span className="wg-cls-item-meta">{session.messages.length}</span>
    <button
      className="wg-cls-item-kill"
      title="Delete session"
      aria-label={`Delete ${session.name}`}
      onClick={(event) => {
        event.stopPropagation();
        onDelete();
      }}
    >
      <Trash2 size={11} />
    </button>
  </div>
);
