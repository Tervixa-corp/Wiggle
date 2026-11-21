import React, { useEffect, useState } from 'react';
import {
  Command,
  FileCode2,
  Folder,
  Minus,
  Plus,
  Search,
  Square,
  X,
} from 'lucide-react';
import { ActivityRail } from '../components/ActivityRail';
import { AgentSwarmView } from '../components/AgentSwarmView';
import { ChatWorkbench } from '../components/ChatWorkbench';
import { CodeDiffEditor } from '../components/CodeDiffEditor';
import { SidePanel } from '../components/SidePanel';
import { Sidebar } from '../components/Sidebar';
import { StatusBar } from '../components/StatusBar';
import { shell } from '../lib/desktopShell';
import type { WiggleStore } from '../store/useWiggleStore';

interface Props {
  store: WiggleStore;
  nativeChrome: boolean;
  sidebarActual: number;
  auxActual: number;
  dragging: 'sidebar' | 'aux' | null;
  beginResize: (kind: 'sidebar' | 'aux') => (event: React.PointerEvent) => void;
}

/**
 * Modern appearance: the Freebuff Desktop shell.
 *
 * A single top row carries the Code/Chat switch and the tab strip — one tab per
 * open session or file, each closable, with a "+" that starts a new chat — next
 * to the window controls. Sessions and projects live in the left column; Files,
 * Terminal, Preview and Context live in the right panel.
 */
export const ModernLayout: React.FC<Props> = ({
  store,
  nativeChrome,
  sidebarActual,
  auxActual,
  dragging,
  beginResize,
}) => {
  const activeFileTab = store.openTabs.find((tab) => tab.path === store.activeFilePath) ?? null;
  const knowledge = store.settings?.interfaceLayout === 'knowledge';
  const agentsEnabled = !knowledge && store.settings?.dynamicWorkflows !== false;

  const [mode, setMode] = useState<'code' | 'chat'>('chat');

  // Open sessions behave like browser tabs: visiting a session adds it, closing
  // removes it, and the strip always includes the current one.
  const [sessionTabs, setSessionTabs] = useState<string[]>(() => []);
  useEffect(() => {
    setSessionTabs((tabs) => (tabs.includes(store.activeSession.id) ? tabs : [...tabs, store.activeSession.id]));
  }, [store.activeSession.id]);

  useEffect(() => {
    if (store.activeFilePath) setMode('code');
  }, [store.activeFilePath]);

  const closeSessionTab = (id: string) => {
    const remaining = sessionTabs.filter((tab) => tab !== id);
    setSessionTabs(remaining);
    if (id === store.activeSession.id) {
      const next = remaining[remaining.length - 1];
      if (next) store.setActiveSessionId(next);
      else store.createSession();
    }
  };

  const beginWindowDrag = (event: React.MouseEvent) => {
    if (!nativeChrome || event.button !== 0) return;
    const target = event.target as HTMLElement;
    if (target.closest('button, input, textarea, a, select, [role="button"]')) return;
    shell.drag();
  };

  const showEditor = mode === 'code' && Boolean(activeFileTab);

  return (
    <>
      <header
        className="wg-titlebar"
        onMouseDown={beginWindowDrag}
        onDoubleClick={(event) => {
          if (!nativeChrome) return;
          const target = event.target as HTMLElement;
          if (target.closest('button, input, textarea, a, select, [role="button"]')) return;
          shell.maximize();
        }}
      >
        <div className="wg-titlebar-left">
          <div className="wg-mode-switch" role="tablist" aria-label="View">
            <button
              role="tab"
              aria-selected={mode === 'code'}
              className={mode === 'code' ? 'is-active' : ''}
              onClick={() => setMode('code')}
              title="Code view"
            >
              Code
            </button>
            <button
              role="tab"
              aria-selected={mode === 'chat'}
              className={mode === 'chat' ? 'is-active' : ''}
              onClick={() => setMode('chat')}
              title="Chat view"
            >
              Chat
            </button>
          </div>

          <div className="wg-tabstrip" role="tablist" aria-label="Open tabs">
            {sessionTabs.map((id) => {
              const session = store.sessions.find((entry) => entry.id === id);
              if (!session) return null;
              const active = mode === 'chat' && session.id === store.activeSession.id;
              return (
                <div
                  key={`session:${id}`}
                  className={`wg-tab ${active ? 'is-active' : ''}`}
                  role="tab"
                  aria-selected={active}
                  tabIndex={0}
                  onClick={() => {
                    setMode('chat');
                    store.setActiveFilePath(null);
                    store.setActiveSessionId(id);
                  }}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter' || event.key === ' ') {
                      event.preventDefault();
                      setMode('chat');
                      store.setActiveFilePath(null);
                      store.setActiveSessionId(id);
                    }
                  }}
                  onAuxClick={(event) => {
                    if (event.button === 1) closeSessionTab(id);
                  }}
                  title={session.name}
                >
                  <span className="wg-tab-label">{session.name}</span>
                  <button
                    className="wg-tab-close"
                    aria-label={`Close ${session.name}`}
                    onClick={(event) => {
                      event.stopPropagation();
                      closeSessionTab(id);
                    }}
                  >
                    <X size={11} />
                  </button>
                </div>
              );
            })}
            {store.openTabs.map((tab) => (
              <div
                key={tab.path}
                className={`wg-tab wg-tab-file ${store.activeFilePath === tab.path && mode === 'code' ? 'is-active' : ''}`}
                onClick={() => {
                  setMode('code');
                  store.setActiveFilePath(tab.path);
                }}
                role="tab"
                aria-selected={store.activeFilePath === tab.path && mode === 'code'}
                tabIndex={0}
                onKeyDown={(event) => {
                  if (event.key === 'Enter' || event.key === ' ') {
                    event.preventDefault();
                    setMode('code');
                    store.setActiveFilePath(tab.path);
                  }
                }}
                onAuxClick={(event) => {
                  if (event.button === 1) store.closeFileTab(tab.path);
                }}
                title={tab.path}
              >
                <FileCode2 size={12} aria-hidden />
                <span className="wg-tab-label mono">{tab.path.split('/').pop()}</span>
                {tab.dirty && <span className="wg-tab-dirty" aria-label="Unsaved changes" />}
                <button
                  className="wg-tab-close"
                  aria-label={`Close ${tab.path}`}
                  onClick={(event) => {
                    event.stopPropagation();
                    store.closeFileTab(tab.path);
                  }}
                >
                  <X size={11} />
                </button>
              </div>
            ))}
            <button
              className="wg-tab-new"
              title="New chat"
              aria-label="New chat"
              onClick={() => {
                store.createSession();
                setMode('chat');
              }}
            >
              <Plus size={13} />
            </button>
          </div>
        </div>

        <div className="wg-titlebar-right">
          <button
            className="wg-tb-btn"
            onClick={() => store.setCmdPaletteOpen(true)}
            title="Command palette (Ctrl+K)"
            aria-label="Command palette"
          >
            <Command size={14} />
          </button>
          <button
            className={`wg-tb-btn ${store.showAux ? 'is-on' : ''}`}
            aria-label="Toggle side panel"
            aria-pressed={store.showAux}
            title="Toggle side panel (Ctrl+J)"
            onClick={() => store.setShowAux((value) => !value)}
          >
            <Search size={14} />
          </button>

          {nativeChrome && (
            <div className="wg-winbtns" role="group" aria-label="Window">
              <button className="wg-winbtn" aria-label="Minimise" title="Minimise" onClick={() => shell.minimize()}>
                <Minus size={13} strokeWidth={1.6} />
              </button>
              <button className="wg-winbtn" aria-label="Maximise" title="Maximise" onClick={() => shell.maximize()}>
                <Square size={9} strokeWidth={1.6} />
              </button>
              <button className="wg-winbtn is-close" aria-label="Close" title="Close" onClick={() => shell.close()}>
                <X size={13} strokeWidth={1.6} />
              </button>
            </div>
          )}
        </div>
      </header>

      <div className="wg-body">
        <ActivityRail
          activeView={store.activeFilePath ? 'files' : store.centerView}
          agentsEnabled={agentsEnabled}
          onSelectChat={() => {
            setMode('chat');
            store.setCenterView('chat');
            store.setActiveFilePath(null);
          }}
          onSelectAgents={() => {
            setMode('chat');
            store.setCenterView('agents');
            store.setActiveFilePath(null);
          }}
          onToggleSidebar={() => store.setShowSidebar((value) => !value)}
          onOpenExtensions={() => {
            store.setSettingsSection('Plugins');
            store.setSettingsOpen(true);
          }}
          onOpenSettings={() => store.setSettingsOpen(true)}
        />

        {store.showSidebar && (
          <>
            <Sidebar
              sessions={store.sessions}
              activeSessionId={store.activeSession.id}
              onSelectSession={(id) => {
                setMode('chat');
                store.setActiveSessionId(id);
              }}
              onNewSession={() => {
                store.createSession();
                setMode('chat');
              }}
              onDeleteSession={store.deleteSession}
              actions={
                <div className="wg-side-actions">
                  <button
                    className="wg-side-workspace"
                    title={store.status?.workspaceRoot || 'Change folder'}
                    onClick={() => {
                      if (nativeChrome) shell.changeWorkspace();
                      else {
                        store.setSettingsSection('System');
                        store.setSettingsOpen(true);
                      }
                    }}
                  >
                    <Folder size={12} />
                    <span>{store.status?.workspaceName || 'workspace'}</span>
                  </button>
                  <button className="wg-side-action-primary" onClick={() => store.createSession()}>
                    <Plus size={13} /> New chat
                  </button>
                  <button
                    className="wg-side-action"
                    onClick={() => {
                      if (nativeChrome) shell.changeWorkspace();
                      else {
                        store.setSettingsSection('System');
                        store.setSettingsOpen(true);
                      }
                    }}
                  >
                    <Folder size={13} /> New project
                  </button>
                </div>
              }
            />
            <div
              className={`wg-resize ${dragging === 'sidebar' ? 'is-dragging' : ''}`}
              role="separator"
              aria-orientation="vertical"
              aria-label="Resize sidebar"
              onPointerDown={beginResize('sidebar')}
            />
          </>
        )}

        <main className="wg-center">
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
          ) : mode === 'code' ? (
            <div className="wg-code-empty">
              <FileCode2 size={18} />
              <p>No file is open.</p>
              <button
                className="btn-flat btn-compact"
                onClick={() => {
                  store.setAuxTab('files');
                  store.setShowAux(true);
                }}
              >
                Open a file from Files
              </button>
            </div>
          ) : store.centerView === 'agents' && agentsEnabled ? (
            <AgentSwarmView store={store} />
          ) : (
            <ChatWorkbench store={store} />
          )}
        </main>

        {store.showAux && (
          <>
            <div
              className={`wg-resize ${dragging === 'aux' ? 'is-dragging' : ''}`}
              role="separator"
              aria-orientation="vertical"
              aria-label="Resize side panel"
              onPointerDown={beginResize('aux')}
            />
            <SidePanel
              store={store}
              style={{ width: auxActual }}
              onClose={() => store.setShowAux(false)}
            />
          </>
        )}
      </div>

      <StatusBar
        status={store.status}
        pendingCount={store.pendingSessionIds.length}
        tokenEstimate={store.tokenEstimate}
      />
    </>
  );
};
