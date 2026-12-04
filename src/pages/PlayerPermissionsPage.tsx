import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Plus, RefreshCw, Save, Trash2 } from 'lucide-react';
import { useAppStore } from '../store';

interface PermissionEntry {
  xuid: string;
  permission: 'visitor' | 'member' | 'operator';
}

interface PermissionFileState {
  path: string;
  exists: boolean;
  entries: PermissionEntry[];
}

export function PlayerPermissionsPage() {
  const { serverStatus, addNotification } = useAppStore();
  const [fileState, setFileState] = useState<PermissionFileState | null>(null);
  const [entries, setEntries] = useState<PermissionEntry[]>([]);
  const [newXuid, setNewXuid] = useState('');
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const [backupPath, setBackupPath] = useState('');

  const loadPermissions = async () => {
    setLoading(true);
    setError('');
    try {
      const state = await invoke<PermissionFileState>('get_player_permissions');
      setFileState(state);
      setEntries(state.entries);
    } catch (caught) {
      const message = String(caught);
      setError(message);
      addNotification({ type: 'error', title: 'No se pudieron leer los permisos', message });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadPermissions();
  }, []);

  const updatePermission = (xuid: string, permission: PermissionEntry['permission']) => {
    setEntries((current) => current.map((entry) => entry.xuid === xuid ? { ...entry, permission } : entry));
  };

  const addPlayer = () => {
    const xuid = newXuid.trim();
    if (!/^\d{1,32}$/.test(xuid)) {
      setError('El XUID debe contener solo dígitos (1–32 caracteres).');
      return;
    }
    if (entries.some((entry) => entry.xuid === xuid)) {
      setError('Ese XUID ya existe en permissions.json.');
      return;
    }
    setEntries((current) => [...current, { xuid, permission: 'member' }]);
    setNewXuid('');
    setError('');
  };

  const save = async () => {
    if (serverStatus.is_running) {
      setError('Detén el servidor antes de editar permissions.json.');
      return;
    }
    if (!window.confirm('Se creará un backup ZIP verificado de permissions.json antes de guardar. ¿Continuar?')) return;
    setSaving(true);
    setError('');
    try {
      const path = await invoke<string>('save_player_permissions', { entries });
      setBackupPath(path);
      await loadPermissions();
      addNotification({ type: 'success', title: 'Permisos guardados', message: `Backup previo: ${path}` });
    } catch (caught) {
      const message = String(caught);
      setError(message);
      addNotification({ type: 'error', title: 'No se pudieron guardar los permisos', message });
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="page">
      <div style={{ marginBottom: 24 }}>
        <h2 style={{ fontSize: '1.5rem', fontWeight: 700, marginBottom: 4 }}>Permisos de jugadores</h2>
        <p style={{ color: 'var(--text-secondary)' }}>
          Edita los niveles de <code>permissions.json</code>. Se exige detener el servidor y guardar un backup verificado.
        </p>
      </div>

      <section className="card">
        <div className="card-header">
          <div>
            <h2 className="card-title">Archivo de permisos</h2>
            {fileState && <small style={{ color: 'var(--text-muted)', overflowWrap: 'anywhere' }}>{fileState.path}</small>}
          </div>
          <button className="btn btn-secondary btn-sm" onClick={() => void loadPermissions()} disabled={loading}>
            <RefreshCw size={16} className={loading ? 'animate-spin' : ''} />Recargar
          </button>
        </div>
        <div className="card-content">
          {error && <p role="alert" style={{ color: 'var(--status-stopped)', marginBottom: 12 }}>{error}</p>}
          {!fileState?.exists && fileState && (
            <p style={{ color: 'var(--status-warning)', marginBottom: 12 }}>
              permissions.json aún no existe. Guardar creará el archivo y conservará un backup del estado vacío.
            </p>
          )}
          <div style={{ display: 'flex', gap: 8, marginBottom: 16 }}>
            <input
              className="form-input"
              placeholder="XUID numérico del jugador"
              value={newXuid}
              onChange={(event) => setNewXuid(event.target.value)}
              onKeyDown={(event) => event.key === 'Enter' && addPlayer()}
              aria-label="XUID nuevo jugador"
            />
            <button className="btn btn-secondary" onClick={addPlayer}><Plus size={16} />Añadir</button>
          </div>
          <div className="table-container">
            <table className="table">
              <thead><tr><th>XUID</th><th>Nivel</th><th>Acción</th></tr></thead>
              <tbody>
                {entries.length === 0 ? (
                  <tr><td colSpan={3} style={{ textAlign: 'center', padding: 24 }}>Sin permisos configurados.</td></tr>
                ) : entries.map((entry) => (
                  <tr key={entry.xuid}>
                    <td><code>{entry.xuid}</code></td>
                    <td>
                      <select
                        className="form-select"
                        value={entry.permission}
                        onChange={(event) => updatePermission(entry.xuid, event.target.value as PermissionEntry['permission'])}
                        aria-label={`Nivel de ${entry.xuid}`}
                      >
                        <option value="visitor">visitor</option>
                        <option value="member">member</option>
                        <option value="operator">operator</option>
                      </select>
                    </td>
                    <td>
                      <button className="btn btn-danger btn-sm" onClick={() => setEntries((current) => current.filter((item) => item.xuid !== entry.xuid))}>
                        <Trash2 size={16} />Quitar
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div style={{ marginTop: 16 }}>
            <button className="btn btn-primary" onClick={() => void save()} disabled={saving || loading || serverStatus.is_running}>
              <Save size={16} />{saving ? 'Guardando...' : 'Crear backup y guardar'}
            </button>
          </div>
          {backupPath && <p role="status" style={{ marginTop: 12, overflowWrap: 'anywhere' }}>Backup verificado: {backupPath}</p>}
        </div>
      </section>
    </div>
  );
}
