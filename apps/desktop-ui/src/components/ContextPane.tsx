import React from 'react';
import type { WiggleStore } from '../store/useWiggleStore';

interface Props {
  store: WiggleStore;
}

const PROMPT_STAGES = [
  'Identity guard',
  'Environment',
  'Project rules',
  'Matched skills',
  'Attachments',
  'Memory',
  'Tool policy',
];

/** Session inventory and prompt-compiler state. Previously inline in App.tsx. */
export const ContextPane: React.FC<Props> = ({ store }) => (
  <div className="wg-aux-scroll">
    <div className="telemetry-section">
      <div className="telemetry-title">Session</div>
      <div className="kv-row">
        <span>Provider</span>
        <strong className="mono">{store.status?.providerId || 'unconfigured'}</strong>
      </div>
      <div className="kv-row">
        <span>Model</span>
        <strong className="mono truncate">{store.status?.model || '—'}</strong>
      </div>
      <div className="kv-row">
        <span>Protocol</span>
        <strong className="mono">{store.status?.protocol || '—'}</strong>
      </div>
      <div className="kv-row">
        <span>Key</span>
        <strong>{store.status?.ready ? 'resolvable' : 'missing'}</strong>
      </div>
      <div className="kv-row">
        <span>Mode</span>
        <strong>{store.agentMode}</strong>
      </div>
      <div className="kv-row">
        <span>Steps</span>
        <strong>{store.settings?.maxSteps ?? 8}</strong>
      </div>
    </div>

    <div className="telemetry-section">
      <div className="telemetry-title">Local inventory</div>
      <div className="kv-row">
        <span>Skills</span>
        <strong>{store.status?.skillsCount ?? 0}</strong>
      </div>
      <div className="kv-row">
        <span>Plugins</span>
        <strong>{store.status?.pluginsCount ?? 0}</strong>
      </div>
      <div className="kv-row">
        <span>Connectors</span>
        <strong>{store.status?.mcpCount ?? 0}</strong>
      </div>
      <div className="kv-row">
        <span>Memories</span>
        <strong>{store.status?.memoryCount ?? 0}</strong>
      </div>
      <div className="kv-row">
        <span>Undo / redo</span>
        <strong>
          {store.status?.undoCount ?? 0} / {store.status?.redoCount ?? 0}
        </strong>
      </div>
    </div>

    <div className="telemetry-section">
      <div className="telemetry-title">Prompt compiler</div>
      {PROMPT_STAGES.map((stage) => (
        <div key={stage} className="kv-row">
          <span>{stage}</span>
          <span className="wg-dot is-ok" aria-hidden />
        </div>
      ))}
    </div>
  </div>
);
