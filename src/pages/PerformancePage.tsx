import { useEffect, useState } from 'react';
import type { FormEvent } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Activity, Cpu, HardDrive, RefreshCw, Save, Users, AlertTriangle } from 'lucide-react';
import { useAppStore } from '../store';
import { formatBytes } from '../utils/helpers';
import type {
  PerformanceMetrics,
  PerformanceSettings,
  PerformanceSettingsSaveResult,
  PlayerInfo,
  PropertiesVersion,
  PropertyDiff,
  PropertyChangeResult,
} from '../types';

const refreshIntervalMs = 1500;

export function PerformancePage() {
  const { config } = useAppStore();
  const [settings, setSettings] = useState<PerformanceSettings | null>(null);
  const [draft, setDraft] = useState<PerformanceSettings | null>(null);
  const [metrics, setMetrics] = useState<PerformanceMetrics | null>(null);
  const [players, setPlayers] = useState<PlayerInfo[]>([]);
  const [settingsError, setSettingsError] = useState('');
  const [metricsError, setMetricsError] = useState('');
  const [playersError, setPlayersError] = useState('');
  const [saveMessage, setSaveMessage] = useState('');
  const [saving, setSaving] = useState(false);
  const [preset, setPreset] = useState('performance');
  const [presetDiff, setPresetDiff] = useState<PropertyDiff[]>([]);
  const [propertiesHistory, setPropertiesHistory] = useState<PropertiesVersion[]>([]);
  const [selectedVersion, setSelectedVersion] = useState<string | null>(null);
  const [historyDiff, setHistoryDiff] = useState<PropertyDiff[]>([]);
  const [historyError, setHistoryError] = useState('');
  const [presetBusy, setPresetBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    invoke<PerformanceSettings>('get_performance_settings')
      .then((loaded) => {
        if (!cancelled) {
          setSettings(loaded);
          setDraft(loaded);
          setSettingsError('');
        }
      })
      .catch((error: unknown) => {
        if (!cancelled) setSettingsError(String(error));
      });
    void loadPropertiesHistory(cancelled);

    const refreshMetrics = async () => {
      try {
        const latest = await invoke<PerformanceMetrics>('get_server_process_metrics');
        if (!cancelled) {
          setMetrics(latest);
          setMetricsError('');
        }
      } catch (error) {
        if (!cancelled) setMetricsError(String(error));
      }
    };
    const refreshPlayers = async () => {
      try {
        const latest = await invoke<PlayerInfo[]>('get_connected_players');
        if (!cancelled) {
          setPlayers(latest);
          setPlayersError('');
        }
      } catch (error) {
        if (!cancelled) setPlayersError(String(error));
      }
    };

    void refreshMetrics();
    void refreshPlayers();
    const metricsTimer = window.setInterval(() => void refreshMetrics(), refreshIntervalMs);
    const playersTimer = window.setInterval(() => void refreshPlayers(), 5000);
    return () => {
      cancelled = true;
      window.clearInterval(metricsTimer);
      window.clearInterval(playersTimer);
    };
  }, []);

  const loadPropertiesHistory = async (_cancelled = false) => {
    try {
      const history = await invoke<PropertiesVersion[]>('get_properties_history', { limit: 50 });
      setPropertiesHistory(history);
      setHistoryError('');
    } catch (error) {
      setHistoryError(String(error));
    }
  };

  const updateDraft = (key: keyof PerformanceSettings, value: string) => {
    setDraft((current) => current ? { ...current, [key]: value } : current);
    setSaveMessage('');
  };

  const saveSettings = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!draft) return;

    setSaving(true);
    setSaveMessage('');
    setSettingsError('');
    try {
      const result = await invoke<PerformanceSettingsSaveResult>('save_performance_settings', {
        settings: draft,
      });
      setSettings(result.settings);
      setDraft(result.settings);
      setSaveMessage(`Guardado. Backup previo: ${result.backup_path}`);
      await loadPropertiesHistory();
    } catch (error) {
      setSettingsError(String(error));
    } finally {
      setSaving(false);
    }
  };

  const previewPreset = async () => {
    setPresetBusy(true);
    setHistoryError('');
    try {
      const diff = await invoke<PropertyDiff[]>('preview_property_preset', { preset });
      setPresetDiff(diff);
    } catch (error) {
      setHistoryError(String(error));
    } finally {
      setPresetBusy(false);
    }
  };

  const applyPreset = async () => {
    if (!presetDiff.length) return;
    if (!window.confirm(`Se creará un backup verificado de server.properties antes de aplicar el preset. ¿Aplicar ${preset}?`)) return;
    setPresetBusy(true);
    try {
      const result = await invoke<PropertyChangeResult>('apply_property_preset', { preset });
      setPresetDiff([]);
      setSaveMessage(`Preset aplicado. Backup previo: ${result.backup_path}. Reinicia el servidor para aplicar los cambios.`);
      const latest = await invoke<PerformanceSettings>('get_performance_settings');
      setSettings(latest);
      setDraft(latest);
      await loadPropertiesHistory();
    } catch (error) {
      setHistoryError(String(error));
    } finally {
      setPresetBusy(false);
    }
  };

  const compareVersion = async (versionId: string) => {
    setSelectedVersion(versionId);
    try {
      const diff = await invoke<PropertyDiff[]>('compare_properties_version', { versionId });
      setHistoryDiff(diff);
      setHistoryError('');
    } catch (error) {
      setHistoryError(String(error));
    }
  };

  const revertVersion = async (versionId: string) => {
    if (!window.confirm('Se creará un backup verificado del archivo actual y se restaurará esta versión. ¿Continuar?')) return;
    setPresetBusy(true);
    try {
      const backupPath = await invoke<string>('revert_properties_version', { versionId });
      const latest = await invoke<PerformanceSettings>('get_performance_settings');
      setSettings(latest);
      setDraft(latest);
      setSaveMessage(`Versión restaurada. Backup previo: ${backupPath}. Reinicia el servidor para aplicar los cambios.`);
      setSelectedVersion(null);
      setHistoryDiff([]);
      await loadPropertiesHistory();
    } catch (error) {
      setHistoryError(String(error));
    } finally {
      setPresetBusy(false);
    }
  };

  const readonlyMode = config?.server?.readonly_mode ?? false;
  const processRunning = metrics?.pid != null;

  return (
    <div className="page">
      <div style={{ marginBottom: '24px' }}>
        <h2 style={{ fontSize: '1.5rem', fontWeight: 700, marginBottom: '4px' }}>Rendimiento</h2>
        <p style={{ color: 'var(--text-secondary)' }}>
          Métricas en vivo del proceso Bedrock y configuración de rendimiento.
        </p>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: '16px' }}>
        <div className="stat-card">
          <div className="stat-icon cyan"><Cpu size={24} /></div>
          <div className="stat-content">
            <div className="stat-value">
              {metrics?.cpu_usage_percent != null
                ? `${metrics.cpu_usage_percent.toFixed(1)}%`
                : 'N/D'}
            </div>
            <div className="stat-label">CPU del proceso</div>
            <div className="stat-change">
              {processRunning ? `PID: ${metrics?.pid}` : 'Servidor no detectado'}
            </div>
          </div>
        </div>
        <div className="stat-card">
          <div className="stat-icon purple"><HardDrive size={24} /></div>
          <div className="stat-content">
            <div className="stat-value">
              {metrics?.memory_bytes != null ? formatBytes(metrics.memory_bytes) : 'N/D'}
            </div>
            <div className="stat-label">RAM del proceso</div>
            <div className="stat-change">Actualización cada 1,5 s</div>
          </div>
        </div>
        <div className="stat-card">
          <div className="stat-icon green"><Users size={24} /></div>
          <div className="stat-content">
            <div className="stat-value">{players.length}</div>
            <div className="stat-label">Jugadores conectados</div>
            <div className="stat-change">Actualización cada 5 s</div>
          </div>
        </div>
      </div>

      {(metricsError || playersError) && (
        <div className="card" style={{ marginTop: '16px', borderColor: 'var(--status-stopped)' }}>
          <div className="card-content" style={{ color: 'var(--status-stopped)' }}>
            {metricsError && <p>Error al consultar métricas: {metricsError}</p>}
            {playersError && <p>Error al consultar jugadores: {playersError}</p>}
          </div>
        </div>
      )}

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(320px, 1fr))', gap: '24px', marginTop: '24px' }}>
        <section className="card">
          <div className="card-header">
            <h2 className="card-title">Jugadores</h2>
            <Activity size={20} />
          </div>

          <section className="card" style={{ marginTop: 24 }}>
            <div className="card-header">
              <h2 className="card-title">Presets con vista previa</h2>
            </div>
            <div className="card-content">
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 12, alignItems: 'end' }}>
                <div style={{ minWidth: 220 }}>
                  <label className="form-label" htmlFor="property-preset">Perfil</label>
                  <select id="property-preset" className="form-select" value={preset} onChange={(event) => { setPreset(event.target.value); setPresetDiff([]); }}>
                    <option value="survival">Supervivencia</option>
                    <option value="creative">Creativo</option>
                    <option value="performance">Rendimiento</option>
                    <option value="friends">Amigos</option>
                  </select>
                </div>
                <button className="btn btn-secondary" onClick={() => void previewPreset()} disabled={presetBusy}>
                  Vista previa del diff
                </button>
                <button className="btn btn-primary" onClick={() => void applyPreset()} disabled={presetBusy || !presetDiff.length || readonlyMode}>
                  Aplicar con backup previo
                </button>
              </div>
              {presetDiff.length > 0 ? (
                <div className="table-container" style={{ marginTop: 16 }}>
                  <table className="table">
                    <thead><tr><th>Propiedad</th><th>Actual</th><th>Propuesta</th></tr></thead>
                    <tbody>{presetDiff.map((change) => (
                      <tr key={change.key}>
                        <td><code>{change.key}</code></td>
                        <td>{change.current ?? '(ausente)'}</td>
                        <td>{change.proposed}</td>
                      </tr>
                    ))}</tbody>
                  </table>
                </div>
              ) : <p style={{ color: 'var(--text-secondary)', marginTop: 12 }}>Genera una vista previa para revisar los cambios antes de aplicarlos.</p>}
            </div>
          </section>

          <section className="card" style={{ marginTop: 24 }}>
            <div className="card-header">
              <h2 className="card-title">Historial de server.properties</h2>
              <button className="btn btn-secondary btn-sm" onClick={() => void loadPropertiesHistory()}>
                <RefreshCw size={16} />Actualizar
              </button>
            </div>
            <div className="card-content">
              {historyError && <p role="alert" style={{ color: 'var(--status-stopped)', marginBottom: 12 }}>{historyError}</p>}
              {propertiesHistory.length === 0 ? (
                <p style={{ color: 'var(--text-secondary)' }}>Los guardados de esta versión aparecerán aquí.</p>
              ) : (
                <div className="table-container">
                  <table className="table">
                    <thead><tr><th>Fecha</th><th>Motivo</th><th>Backup previo</th><th>Acciones</th></tr></thead>
                    <tbody>{propertiesHistory.map((version) => (
                      <tr key={version.id}>
                        <td>{new Date(version.created_at).toLocaleString()}</td>
                        <td>{version.reason}</td>
                        <td style={{ maxWidth: 260, overflowWrap: 'anywhere' }}>{version.backup_path}</td>
                        <td style={{ display: 'flex', gap: 8 }}>
                          <button className="btn btn-secondary btn-sm" onClick={() => void compareVersion(version.id)}>Comparar</button>
                          <button className="btn btn-danger btn-sm" disabled={presetBusy || readonlyMode} onClick={() => void revertVersion(version.id)}>Revertir</button>
                        </td>
                      </tr>
                    ))}</tbody>
                  </table>
                </div>
              )}
              {selectedVersion && (
                <div style={{ marginTop: 16 }}>
                  <h3 style={{ marginBottom: 8 }}>Diff contra la versión seleccionada</h3>
                  {historyDiff.length === 0 ? <p>No hay diferencias.</p> : (
                    <ul>{historyDiff.map((change) => (
                      <li key={change.key}><code>{change.key}</code>: {change.current ?? '(ausente)'} → {change.proposed || '(ausente)'}</li>
                    ))}</ul>
                  )}
                </div>
              )}
            </div>
          </section>
          <div className="card-content">
            {players.length === 0 ? (
              <p style={{ color: 'var(--text-secondary)' }}>No hay jugadores conectados.</p>
            ) : (
              <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
                {players.map((player) => (
                  <div key={player.xuid || player.name} style={{ display: 'flex', justifyContent: 'space-between', gap: '12px' }}>
                    <span>{player.name}</span>
                    <span style={{ color: 'var(--text-secondary)' }}>
                      {player.ping == null ? '—' : `${player.ping} ms`}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </section>

        <section className="card">
          <div className="card-header">
            <h2 className="card-title">Propiedades del servidor</h2>
          </div>
          <div className="card-content">
            <div style={{ display: 'flex', alignItems: 'flex-start', gap: '10px', padding: '12px', marginBottom: '16px', borderRadius: '8px', background: 'var(--glass-bg)', border: '1px solid var(--glass-border)' }}>
              <AlertTriangle size={18} style={{ flexShrink: 0, color: 'var(--color-accent-cyan)' }} />
              <span style={{ color: 'var(--text-secondary)', fontSize: '0.9rem' }}>
                Guardar crea primero un backup de server.properties. Los cambios requieren reiniciar el servidor para aplicarse.
              </span>
            </div>

            {settingsError && (
              <p role="alert" style={{ color: 'var(--status-stopped)', marginBottom: '12px' }}>
                {settingsError}
              </p>
            )}
            {saveMessage && (
              <p role="status" style={{ color: 'var(--status-running)', marginBottom: '12px', overflowWrap: 'anywhere' }}>
                {saveMessage}
              </p>
            )}

            {draft && (
              <form onSubmit={saveSettings}>
                <div className="form-group">
                  <label htmlFor="view-distance">View distance (5–32)</label>
                  <input
                    id="view-distance"
                    type="number"
                    min="5"
                    max="32"
                    step="1"
                    required
                    value={draft.view_distance}
                    onChange={(event) => updateDraft('view_distance', event.target.value)}
                  />
                </div>
                <div className="form-group">
                  <label htmlFor="tick-distance">Tick distance (4–12)</label>
                  <input
                    id="tick-distance"
                    type="number"
                    min="4"
                    max="12"
                    step="1"
                    required
                    value={draft.tick_distance}
                    onChange={(event) => updateDraft('tick_distance', event.target.value)}
                  />
                </div>
                <div className="form-group">
                  <label htmlFor="max-threads">Max threads (0–256)</label>
                  <input
                    id="max-threads"
                    type="number"
                    min="0"
                    max="256"
                    step="1"
                    required
                    value={draft.max_threads}
                    onChange={(event) => updateDraft('max_threads', event.target.value)}
                  />
                  <small style={{ color: 'var(--text-secondary)' }}>0 permite que Bedrock elija automáticamente.</small>
                </div>
                {readonlyMode && (
                  <p style={{ color: 'var(--status-stopped)', marginBottom: '12px' }}>
                    El modo de solo lectura está activado; desactívalo en Configuración para guardar cambios.
                  </p>
                )}
                <button className="btn btn-primary" type="submit" disabled={saving || readonlyMode || !settings}>
                  {saving ? <RefreshCw size={18} className="spin" /> : <Save size={18} />}
                  <span>{saving ? 'Guardando...' : 'Crear backup y guardar'}</span>
                </button>
              </form>
            )}

            {!draft && !settingsError && (
              <p style={{ color: 'var(--text-secondary)' }}>Cargando server.properties...</p>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}
