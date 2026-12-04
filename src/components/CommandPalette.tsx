import { useEffect, useMemo, useState } from 'react';
import { Search, X } from 'lucide-react';
import { useAppStore } from '../store';

const pages = [
  ['dashboard', 'Inicio'],
  ['performance', 'Rendimiento'],
  ['addons', 'Addons'],
  ['curseforge', 'CurseForge'],
  ['packtest', 'Prueba de Packs'],
  ['migration', 'Migración'],
  ['worlds', 'Mundos'],
  ['players', 'Jugadores'],
  ['console', 'Consola'],
  ['playit', 'Playit'],
  ['backups', 'Backups'],
  ['settings', 'Configuración'],
  ['doctor', 'Doctor'],
  ['automation', 'Webhook y tareas'],
  ['permissions', 'Permisos'],
  ['statistics', 'Estadísticas'],
] as const;

interface PaletteAction {
  id: string;
  label: string;
  description: string;
  run: () => void | Promise<void>;
}

export function CommandPalette() {
  const {
    setActivePage, startServer, stopServer, restartServer,
    createFullBackup, sendCommand, addNotification,
  } = useAppStore();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [selected, setSelected] = useState(0);
  const [running, setRunning] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        setOpen((current) => !current);
        setError('');
        return;
      }
      if ((event.ctrlKey || event.metaKey) && /^[1-9]$/.test(event.key)) {
        event.preventDefault();
        setActivePage(pages[Number(event.key) - 1][0]);
        setOpen(false);
        return;
      }
      if (event.key === 'Escape') setOpen(false);
    };
    const openFromButton = () => {
      setOpen(true);
      setError('');
    };
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('sbi-open-command-palette', openFromButton);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('sbi-open-command-palette', openFromButton);
    };
  }, [setActivePage]);

  useEffect(() => {
    if (open) {
      setQuery('');
      setSelected(0);
    }
  }, [open]);

  const actions = useMemo<PaletteAction[]>(() => [
    ...pages.map(([id, label]) => ({
      id: `page:${id}`,
      label: `Ir a ${label}`,
      description: 'Abrir pestaña',
      run: () => setActivePage(id),
    })),
    {
      id: 'server:start',
      label: 'Iniciar servidor',
      description: 'Arranca Bedrock y espera confirmación de inicio',
      run: startServer,
    },
    {
      id: 'server:stop',
      label: 'Detener servidor',
      description: 'Detiene el servidor de forma controlada',
      run: stopServer,
    },
    {
      id: 'server:restart',
      label: 'Reiniciar servidor',
      description: 'Detiene y vuelve a iniciar Bedrock',
      run: restartServer,
    },
    {
      id: 'backup:create',
      label: 'Crear backup completo',
      description: 'Disponible solo con el servidor detenido',
      run: async () => {
        if (!window.confirm('Se creará un backup ZIP verificado. ¿Continuar?')) return;
        await createFullBackup();
      },
    },
  ], [createFullBackup, restartServer, setActivePage, startServer, stopServer]);

  const commandQuery = query.trim();
  const isSayCommand = /^say\s+\S/i.test(commandQuery);
  const filteredActions = actions.filter((action) => {
    const searchable = `${action.label} ${action.description}`.toLocaleLowerCase();
    return searchable.includes(commandQuery.toLocaleLowerCase());
  });

  const execute = async (action?: PaletteAction) => {
    setRunning(true);
    setError('');
    try {
      if (isSayCommand) {
        const sent = await sendCommand(commandQuery);
        if (!sent) throw new Error('El servidor no aceptó el comando.');
        addNotification({ type: 'success', title: 'Comando enviado', message: commandQuery });
      } else if (action) {
        await action.run();
        if (action.id.startsWith('page:')) setActivePage(action.id.slice('page:'.length));
      } else {
        return;
      }
      setOpen(false);
    } catch (caught) {
      const message = caught instanceof Error ? caught.message : String(caught);
      setError(message);
      addNotification({ type: 'error', title: 'No se pudo ejecutar la acción', message });
    } finally {
      setRunning(false);
    }
  };

  if (!open) return null;

  return (
    <div
      className="modal-overlay"
      style={{ zIndex: 1200, alignItems: 'flex-start', paddingTop: '14vh' }}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) setOpen(false);
      }}
    >
      <section
        role="dialog"
        aria-modal="true"
        aria-label="Paleta de comandos"
        className="card"
        style={{ width: 'min(680px, calc(100vw - 32px))', maxHeight: '72vh', overflow: 'hidden' }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 12, padding: 16, borderBottom: '1px solid var(--glass-border)' }}>
          <Search size={20} color="var(--text-muted)" />
          <input
            autoFocus
            aria-label="Buscar acciones"
            className="form-input"
            placeholder="Buscar acción o escribe: say mensaje"
            value={query}
            onChange={(event) => { setQuery(event.target.value); setSelected(0); }}
            onKeyDown={(event) => {
              if (event.key === 'ArrowDown') {
                event.preventDefault();
                setSelected((value) => Math.min(value + 1, Math.max(filteredActions.length - 1, 0)));
              } else if (event.key === 'ArrowUp') {
                event.preventDefault();
                setSelected((value) => Math.max(value - 1, 0));
              } else if (event.key === 'Enter') {
                event.preventDefault();
                void execute(filteredActions[selected]);
              }
            }}
            style={{ border: 0, background: 'transparent', boxShadow: 'none' }}
          />
          <button className="btn btn-ghost btn-icon" title="Cerrar" onClick={() => setOpen(false)}>
            <X size={18} />
          </button>
        </div>
        <div style={{ maxHeight: '52vh', overflowY: 'auto', padding: 8 }}>
          {isSayCommand ? (
            <button className="nav-item" style={{ width: '100%' }} onClick={() => void execute()}>
              <span>
                <strong>Enviar a consola: {commandQuery}</strong>
                <small style={{ display: 'block', color: 'var(--text-muted)' }}>Comando say al servidor activo</small>
              </span>
            </button>
          ) : filteredActions.length ? filteredActions.map((action, index) => (
            <button
              key={action.id}
              className={`nav-item ${selected === index ? 'active' : ''}`}
              style={{ width: '100%', justifyContent: 'space-between' }}
              onMouseEnter={() => setSelected(index)}
              onClick={() => void execute(action)}
              disabled={running}
            >
              <span>
                <strong>{action.label}</strong>
                <small style={{ display: 'block', color: 'var(--text-muted)' }}>{action.description}</small>
              </span>
              <span style={{ color: 'var(--text-muted)', fontSize: 12 }}>Enter</span>
            </button>
          )) : <p style={{ padding: 20, color: 'var(--text-muted)' }}>No hay acciones coincidentes.</p>}
        </div>
        {error && <div role="alert" style={{ padding: '12px 16px', color: 'var(--status-stopped)', borderTop: '1px solid var(--glass-border)' }}>{error}</div>}
        <div style={{ padding: '8px 16px', color: 'var(--text-muted)', fontSize: 12, borderTop: '1px solid var(--glass-border)' }}>
          Ctrl+K abrir/cerrar · Flechas para navegar · Esc cerrar
        </div>
      </section>
    </div>
  );
}
