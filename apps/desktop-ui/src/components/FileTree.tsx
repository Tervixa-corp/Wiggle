import React, { useState } from 'react';
import { ChevronDown, FileCode2, Folder } from 'lucide-react';
import type { FileNode } from '../store/useWiggleStore';

export interface FlatFile {
  path: string;
  name: string;
}

export function flattenFiles(nodes: FileNode[], out: FlatFile[] = []): FlatFile[] {
  for (const node of nodes) {
    if (node.isDir && node.children) flattenFiles(node.children, out);
    else if (!node.isDir) out.push({ path: node.path, name: node.name });
  }
  return out;
}

interface TreeProps {
  nodes: FileNode[];
  depth: number;
  activeFilePath: string | null;
  onOpenFile: (path: string) => void;
  /** Row class for the host layout: `wg-tree-row` or `wg-cls-row`. */
  rowClass?: string;
  /** Indent step in px, so a narrow panel can be tighter than the sidebar. */
  indentStep?: number;
  /** Whether top-level folders start expanded. Defaults to true at depth 0. */
  defaultOpen?: boolean;
}

/** One folder/file row tree, shared by the modern sidebar and the classic column. */
export const FileTree: React.FC<TreeProps> = ({
  nodes,
  depth,
  activeFilePath,
  onOpenFile,
  rowClass = 'wg-tree-row',
  indentStep = 12,
  defaultOpen,
}) => (
  <>
    {nodes.map((node) => (
      <TreeNode
        key={node.path}
        node={node}
        depth={depth}
        activeFilePath={activeFilePath}
        onOpenFile={onOpenFile}
        rowClass={rowClass}
        indentStep={indentStep}
        defaultOpen={defaultOpen}
      />
    ))}
  </>
);

interface TreeNodeProps {
  node: FileNode;
  depth: number;
  activeFilePath: string | null;
  onOpenFile: (path: string) => void;
  rowClass?: string;
  indentStep?: number;
  defaultOpen?: boolean;
}

const TreeNode: React.FC<TreeNodeProps> = ({
  node,
  depth,
  activeFilePath,
  onOpenFile,
  rowClass = 'wg-tree-row',
  indentStep = 12,
  defaultOpen,
}) => {
  const [open, setOpen] = useState(defaultOpen ?? depth === 0);
  const indent = 6 + depth * indentStep;

  if (node.isDir) {
    return (
      <>
        <button
          className={rowClass}
          style={{ paddingLeft: `${indent}px` }}
          onClick={() => setOpen((value) => !value)}
          title={node.path}
        >
          <ChevronDown size={12} className={`wg-tree-caret ${open ? 'is-open' : ''}`} aria-hidden />
          <Folder size={12} className="wg-item-icon" aria-hidden />
          <span className="wg-tree-name">{node.name}</span>
          {typeof node.children?.length === 'number' && (
            <span className="wg-item-meta">{node.children.length}</span>
          )}
        </button>
        {open && node.children ? (
          <FileTree
            nodes={node.children}
            depth={depth + 1}
            activeFilePath={activeFilePath}
            onOpenFile={onOpenFile}
            rowClass={rowClass}
            indentStep={indentStep}
          />
        ) : null}
      </>
    );
  }

  return (
    <button
      className={`${rowClass} ${activeFilePath === node.path ? 'is-active' : ''}`}
      style={{ paddingLeft: `${indent + 18}px` }}
      onClick={() => onOpenFile(node.path)}
      title={node.path}
    >
      <FileCode2 size={12} className="wg-item-icon" aria-hidden />
      <span className="wg-tree-name">{node.name}</span>
    </button>
  );
};
