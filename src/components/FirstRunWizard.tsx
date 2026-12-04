import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { CheckCircle, FolderOpen, Server, X } from 'lucide-react';

type Finding = {
  id: string;
  title: string;
  severity: 'success' | 'info' | 'warning' | 'error';
  message: string;
  safe_action: string | null;
};

type SetupValidation = {
  valid: boolean;
  path: string;
  executable_path: string | null;
  findings: Finding[];
};

type ServerConfig = {
  server_path: string;
  server_executable: string;
  playit_path: string;
  auto_start_playit: boolean;
  auto_start_server: boolean;
  readonly_mode: boolean;
};

type AppConfig = {
  server: ServerConfig;
};

const DEFAULT_SERVER_EXECUTABLE = 'bedrock_server.exe';

type Props = {
  onComplete?: () => void;
  onDismiss?: () => void;
  forceOpen?: boolean;
};

export function FirstRunWizard({ onComplete, onDismiss, forceOpen = false }: Props) {
  const [visible, setVisible] = useState(false);
  const [path, setPath] = useState('');
  const [findings, setFindings] = useState<Finding[]>([]);
  const [checking, setChecking] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => {
    if (forceOpen) setVisible(true);
  }, [forceOpen]);

  useEffect(() => {
    let active = true;
    const detectConfiguration = async () => {
      try {
        const config = await invoke<AppConfig>('get_config');
        const serverPath = config.server?.server_path?.trim() || '';
        if (!serverPath) {
          if (active) {
            setPath('');
            setVisible(true);
          }
          return;
        }
        const result = await invoke<SetupValidation>('validate_server_setup', {
          path: serverPath,
          executable: config.server.server_executable || 'bedrock_server.exe',
        });
        if (active) {
          setPath(serverPath);
          setFindings(result.findings);
          if (!result.valid) setVisible(true);
        }
      } catch (reason) {
        if (active) {
          setVisible(true);
          setError(`No se pudo validar la configuración actual: ${String(reason)}`);
        }
      }
    };
    void detectConfiguration();
    return () => {
      active = false;
    };
  }, []);

  const selectDirectory = async () => {
    setError('');
    try {
      const selected = await invoke<string | null>('select_server_directory');
      if (!selected) return;
      setPath(selected);
      setChecking(true);
      const validation = await invoke<SetupValidation>('validate_server_setup', {
        path: selected,
        executable: DEFAULT_SERVER_EXECUTABLE,
      });
      setFindings(validation.findings);
      if (!validation.valid) {
        setError('La carpeta aún tiene problemas obligatorios. Corrígelos antes de guardar.');
      }
    } catch (reason) {
      setError(`No se pudo validar la carpeta: ${String(reason)}`);
    } finally {
      setChecking(false);
    }
  };

  const saveConfiguration = async () => {
    setError('');
    setChecking(true);
    try {
      const config = await invoke<AppConfig>('get_config');
      const executable = DEFAULT_SERVER_EXECUTABLE;
      const validation = await invoke<SetupValidation>('validate_server_setup', {
        path,
        executable,
      });
      setFindings(validation.findings);
      if (!validation.valid) {
        setError('La validación no fue aprobada. No se guardó ningún cambio.');
        return;
      }

      setSaving(true);
      await invoke<boolean>('update_server_config_cmd', {
        config: {
          ...config.server,
          server_path: validation.path,
          server_executable: executable,
        },
      });
      setVisible(false);
      onComplete?.();
    } catch (reason) {
      setError(`No se pudo guardar la configuración: ${String(reason)}`);
    } finally {
      setChecking(false);
      setSaving(false);
    }
  };

  if (!visible) return null;

  const hasBlockingFinding = findings.some((item) => item.severity === 'error');
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="first-run-title"
      style={{
        position: 'fixed',
        inset: 0,
        zIndex: 1000,
        display: 'grid',
        placeItems: 'center',
        padding: 20,
        background: 'rgba(0, 0, 0, 0.72)',
      }}
    >
      <section className="card" style={{ width: 'min(680px, 100%)', maxHeight: '90vh', overflow: 'auto' }}>
        <div className="card-header" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <div style={{ display: 'flex', gap: 12, alignItems: 'center' }}>
            <div className="stat-icon cyan"><Server size={22} /></div>
            <div>
              <h2 id="first-run-title" className="card-title">Configura tu servidor Bedrock</h2>
              <p style={{ color: 'var(--text-secondary)', margin: '4px 0 0' }}>
                Primero validaremos la carpeta; solo entonces guardaremos su ruta.
              </p>
            </div>
          </div>
          <button className="btn btn-secondary" aria-label="Cerrar asistente" onClick={() => {
            setVisible(false);
            onDismiss?.();
          }}>
            <X size={18} />
          </button>
        </div>

        <div className="card-content">
          <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap' }}>
            <button className="btn btn-secondary" onClick={selectDirectory} disabled={checking || saving}>
              <FolderOpen size={18} />
              {checking ? 'Validando…' : 'Seleccionar carpeta'}
            </button>
            {path && (
              <button
                className="btn btn-primary"
                onClick={saveConfiguration}
                disabled={checking || saving || hasBlockingFinding}
              >
                <CheckCircle size={18} />
                {saving ? 'Guardando…' : 'Validar y guardar'}
              </button>
            )}
          </div>

          {path && (
            <p style={{ margin: '14px 0', color: 'var(--text-secondary)', overflowWrap: 'anywhere' }}>
              Carpeta seleccionada: <strong>{path}</strong>
            </p>
          )}

          {error && (
            <p role="alert" style={{ color: 'var(--status-stopped)', marginTop: 14 }}>{error}</p>
          )}

          {findings.length > 0 && (
            <div style={{ display: 'grid', gap: 8, marginTop: 16 }}>
              {findings.map((item) => (
                <div key={item.id} style={{ padding: 12, borderRadius: 8, background: 'var(--bg-secondary)' }}>
                  <strong>{item.title}</strong>
                  <span style={{ marginLeft: 8, color: item.severity === 'error' ? 'var(--status-stopped)' : 'var(--text-secondary)' }}>
                    {item.severity === 'error' ? 'Requerido' : item.severity === 'warning' ? 'Aviso' : 'Correcto'}
                  </span>
                  <p style={{ margin: '5px 0 0', color: 'var(--text-secondary)' }}>{item.message}</p>
                </div>
              ))}
            </div>
          )}
          <p style={{ color: 'var(--text-muted)', fontSize: '0.85rem', marginTop: 16 }}>
            Este asistente no inicia el servidor, no modifica archivos del servidor y no cambia el firewall.
          </p>
        </div>
      </section>
    </div>
  );
}
