import React, { useCallback, useEffect, useRef, useState } from 'react';
import { CommandPalette } from './components/CommandPalette';
import { SettingsModal } from './components/SettingsModal';
import { ClassicLayout } from './layouts/ClassicLayout';
import { ModernLayout } from './layouts/ModernLayout';
import { clamp } from './layouts/shared';
import { desktopShell, shell } from './lib/desktopShell';
import { matchesShortcut, shortcutFor } from './lib/shortcuts';
import { useWiggleStore } from './store/useWiggleStore';

const SIDEBAR_MIN = 200;
const SIDEBAR_MAX = 420;
const AUX_MIN = 280;
const AUX_MAX = 680;
const CENTER_MIN = 380;

function readWidth(key: string, fallback: number, min: number, max: number) {
  if (typeof window === 'undefined') return fallback;
  const stored = Number(window.localStorage.getItem(key));
  return Number.isFinite(stored) && stored > 0 ? clamp(stored, min, max) : fallback;
}

/**
 * Application shell: shared state, keyboard shortcuts, overlays, and the switch
 * between the two appearances. The chrome itself lives in layouts/.
 */
export function App() {
  const store = useWiggleStore();
  const nativeChrome = desktopShell();
  const [sidebarWidth, setSidebarWidth] = useState(() =>
    readWidth('wg-sidebar-w', 264, SIDEBAR_MIN, SIDEBAR_MAX),
  );
  const [auxWidth, setAuxWidth] = useState(() => readWidth('wg-aux-w', 380, AUX_MIN, AUX_MAX));
  const [viewportWidth, setViewportWidth] = useState(() =>
    typeof window === 'undefined' ? 1440 : window.innerWidth,
  );
  const [dragging, setDragging] = useState<'sidebar' | 'aux' | null>(null);
  const dragRef = useRef({ startX: 0, startWidth: 0, kind: 'sidebar' as 'sidebar' | 'aux' });

  const uiTheme = store.settings?.uiTheme === 'modern' ? 'modern' : 'classic';

  useEffect(() => {
    window.localStorage.setItem('wg-sidebar-w', String(sidebarWidth));
  }, [sidebarWidth]);

  useEffect(() => {
    window.localStorage.setItem('wg-aux-w', String(auxWidth));
  }, [auxWidth]);

  useEffect(() => {
    const onResize = () => setViewportWidth(window.innerWidth);
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  const overrides = store.settings?.shortcutOverrides ?? {};

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (matchesShortcut(event, shortcutFor('palette', overrides))) {
        event.preventDefault();
        store.setCmdPaletteOpen((value) => !value);
        return;
      }
      if (matchesShortcut(event, shortcutFor('settings', overrides))) {
        event.preventDefault();
        store.setSettingsOpen(true);
        return;
      }
      if (matchesShortcut(event, shortcutFor('sidebar', overrides))) {
        event.preventDefault();
        store.setShowSidebar((value) => !value);
        return;
      }
      if (matchesShortcut(event, shortcutFor('aux', overrides))) {
        event.preventDefault();
        store.setShowAux((value) => !value);
        return;
      }
      if (matchesShortcut(event, shortcutFor('newSession', overrides))) {
        event.preventDefault();
        store.createSession();
        return;
      }
      if (event.key === 'Escape') {
        store.setSettingsOpen(false);
        store.setCmdPaletteOpen(false);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
    // The store setters are stable state setters.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [overrides]);

  const beginResize = useCallback(
    (kind: 'sidebar' | 'aux') => (event: React.PointerEvent) => {
      event.preventDefault();
      dragRef.current = {
        startX: event.clientX,
        startWidth: kind === 'sidebar' ? sidebarWidth : auxWidth,
        kind,
      };
      setDragging(kind);

      const onMove = (moveEvent: PointerEvent) => {
        const { startX, startWidth, kind: active } = dragRef.current;
        const delta = moveEvent.clientX - startX;
        if (active === 'sidebar') {
          setSidebarWidth(clamp(startWidth + delta, SIDEBAR_MIN, SIDEBAR_MAX));
        } else {
          setAuxWidth(clamp(startWidth - delta, AUX_MIN, AUX_MAX));
        }
      };

      const onUp = () => {
        setDragging(null);
        document.body.style.cursor = '';
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
      };

      document.body.style.cursor = 'col-resize';
      window.addEventListener('pointermove', onMove);
      window.addEventListener('pointerup', onUp);
    },
    [sidebarWidth, auxWidth],
  );

  // The window can shrink to 900px; cap the auxiliary pane rather than letting
  // it squeeze the centre to a sliver.
  const sidebarActual = store.showSidebar
    ? clamp(sidebarWidth, SIDEBAR_MIN, Math.max(SIDEBAR_MIN, viewportWidth - CENTER_MIN - AUX_MIN - 52))
    : 0;
  const auxCap = Math.max(
    AUX_MIN,
    viewportWidth - 48 - (store.showSidebar ? sidebarActual + 1 : 0) - CENTER_MIN,
  );
  const auxActual = Math.min(auxWidth, auxCap);

  return (
    <div
      className={`wg-app ${nativeChrome ? 'is-native' : 'is-hosted'}`}
      data-shell={uiTheme}
      style={
        {
          '--wg-sidebar-w': `${sidebarActual}px`,
          '--wg-aux-w': `${auxActual}px`,
        } as React.CSSProperties
      }
    >
      {uiTheme === 'modern' ? (
        <ModernLayout
          store={store}
          nativeChrome={nativeChrome}
          sidebarActual={sidebarActual}
          auxActual={auxActual}
          dragging={dragging}
          beginResize={beginResize}
        />
      ) : (
        <ClassicLayout store={store} nativeChrome={nativeChrome} />
      )}

      <SettingsModal store={store} />

      <CommandPalette
        open={store.cmdPaletteOpen}
        onClose={() => store.setCmdPaletteOpen(false)}
        tree={store.tree}
        onOpenFile={(path) => void store.openFile(path)}
        onAction={(action) => {
          if (action === 'new-session') store.createSession();
          if (action === 'change-workspace') {
            if (nativeChrome) shell.changeWorkspace();
          }
          if (action === 'chat') {
            store.setCenterView('chat');
            store.setActiveFilePath(null);
          }
          if (action === 'swarm') {
            store.setCenterView('agents');
            store.setActiveFilePath(null);
          }
          if (action === 'toggle-sidebar') store.setShowSidebar((value) => !value);
          if (action === 'toggle-aux') store.setShowAux((value) => !value);
          if (action === 'browser') {
            store.setShowAux(true);
            store.setAuxTab('browser');
          }
          if (action === 'settings') {
            store.setSettingsSection('Models');
            store.setSettingsOpen(true);
          }
          if (action === 'settings-appearance') {
            store.setSettingsSection('Appearance');
            store.setSettingsOpen(true);
          }
          if (action === 'connectors' || action === 'plugins') {
            store.setSettingsSection('Plugins');
            store.setSettingsOpen(true);
          }
          if (action === 'skills') {
            store.setSettingsSection('Skills');
            store.setSettingsOpen(true);
          }
          if (action === 'memory') {
            store.setSettingsSection('Memory');
            store.setSettingsOpen(true);
          }
          if (action === 'keybindings') {
            store.setSettingsSection('Shortcuts');
            store.setSettingsOpen(true);
          }
          if (action === 'undo') void store.runUndo();
          if (action === 'redo') void store.runRedo();
          if (action === 'cycle-theme') {
            const themes = ['system', 'dark', 'light', 'graphite', 'midnight', 'porcelain'];
            const current = store.settings?.theme || 'dark';
            const at = themes.indexOf(current);
            void store.saveSettings({ theme: themes[(at + 1) % themes.length] });
          }
        }}
      />
    </div>
  );
}
