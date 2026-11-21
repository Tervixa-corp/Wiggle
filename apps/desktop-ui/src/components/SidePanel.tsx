import React from 'react';
import { Activity, FolderTree, Globe, SquareTerminal, X } from 'lucide-react';
import type { WiggleStore } from '../store/useWiggleStore';
import { BrowserPane } from './BrowserPane';
import { ContextPane } from './ContextPane';
import { ExplorerPane } from './ExplorerPane';
import { TerminalPane } from './TerminalPane';

interface Props {
  store: WiggleStore;
  onClose?: () => void;
  className?: string;
  style?: React.CSSProperties;
}

const TABS = [
  { id: 'files' as const, label: 'Files', icon: FolderTree },
  { id: 'terminal' as const, label: 'Terminal', icon: SquareTerminal },
  { id: 'browser' as const, label: 'Preview', icon: Globe },
  { id: 'inspector' as const, label: 'Context', icon: Activity },
];

/**
 * The right-hand panel. Files, Terminal, Preview and Context are tabs here in
 * both appearances, matching Freebuff and opencode — never in the centre pane.
 */
export const SidePanel: React.FC<Props> = ({ store, onClose, className, style }) => (
  <aside className={`wg-aux ${className ?? ''}`} style={style} aria-label="Side panel">
    <div className="wg-aux-head">
      {TABS.map((entry) => {
        const Icon = entry.icon;
        return (
          <button
            key={entry.id}
            className={`wg-aux-tab ${store.auxTab === entry.id ? 'is-active' : ''}`}
            aria-selected={store.auxTab === entry.id}
            role="tab"
            onClick={() => store.setAuxTab(entry.id)}
          >
            <Icon size={11} aria-hidden />
            <span>{entry.label}</span>
          </button>
        );
      })}
      <span className="wg-aux-tabs-spacer" />
      {onClose && (
        <button className="wg-sidebar-action" aria-label="Close panel" title="Close panel" onClick={onClose}>
          <X size={12} />
        </button>
      )}
    </div>

    <div className="wg-aux-body">
      {store.auxTab === 'files' && <ExplorerPane store={store} />}
      {store.auxTab === 'terminal' && (
        <TerminalPane
          log={store.terminalLog}
          onRunCommand={store.runTerminalCommand}
          onClear={() => store.setTerminalLog('')}
          onAttachTerminal={(output) => {
            store.setAttachments((previous) => [
              ...previous,
              { id: crypto.randomUUID(), type: 'terminal', label: 'output', content: output },
            ]);
            store.setCenterView('chat');
            store.setActiveFilePath(null);
          }}
        />
      )}
      {store.auxTab === 'browser' && <BrowserPane home={store.settings?.browserHome || ''} />}
      {store.auxTab === 'inspector' && <ContextPane store={store} />}
    </div>
  </aside>
);
