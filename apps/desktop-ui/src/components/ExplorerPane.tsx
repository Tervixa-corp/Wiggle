import React, { useMemo, useState } from 'react';
import { ChevronDown, FileCode2, Search } from 'lucide-react';
import type { WiggleStore } from '../store/useWiggleStore';
import { FileTree, flattenFiles } from './FileTree';

interface Props {
  store: WiggleStore;
}

/** Workspace explorer for the right-hand panel. */
export const ExplorerPane: React.FC<Props> = ({ store }) => {
  const [query, setQuery] = useState('');
  // Folders start closed: an unexpanded tree is a map, not a flood.
  const [collapsed, setCollapsed] = useState(true);
  const files = useMemo(() => flattenFiles(store.tree), [store.tree]);
  const needle = query.trim().toLowerCase();
  const matches = useMemo(
    () => (needle ? files.filter((file) => file.path.toLowerCase().includes(needle)).slice(0, 60) : []),
    [files, needle],
  );

  return (
    <div className="wg-explorer">
      <div className="wg-explorer-head">
        <span className="wg-explorer-title">
          {store.status?.workspaceName || 'workspace'}
          <span className="wg-explorer-count">{files.length}</span>
        </span>
        <button
          className="wg-explorer-toggle"
          title={collapsed ? 'Expand all folders' : 'Collapse all folders'}
          aria-label={collapsed ? 'Expand all folders' : 'Collapse all folders'}
          onClick={() => setCollapsed((value) => !value)}
        >
          <ChevronDown size={12} className={collapsed ? 'is-collapsed' : ''} />
        </button>
      </div>

      <div className="wg-explorer-search">
        <Search size={12} aria-hidden />
        <input
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder="Filter files"
          aria-label="Filter files"
          spellCheck={false}
        />
      </div>

      <div className="wg-explorer-scroll">
        {store.tree.length === 0 && (
          <div className="wg-explorer-empty">No files in this workspace yet.</div>
        )}
        {needle && matches.length === 0 && (
          <div className="wg-explorer-empty">No file matches “{query.trim()}”.</div>
        )}
        {needle
          ? matches.map((file) => (
              <button
                key={file.path}
                className={`wg-explorer-match ${store.activeFilePath === file.path ? 'is-active' : ''}`}
                onClick={() => void store.openFile(file.path)}
                title={file.path}
              >
                <FileCode2 size={12} aria-hidden />
                <span className="mono">{file.path}</span>
              </button>
            ))
          : store.tree.length > 0 && (
              <FileTree
                key={collapsed ? 'collapsed' : 'open'}
                nodes={store.tree}
                depth={0}
                defaultOpen={!collapsed}
                activeFilePath={store.activeFilePath}
                onOpenFile={(path) => void store.openFile(path)}
              />
            )}
      </div>
    </div>
  );
};
