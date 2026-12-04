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
    } catch (error) {
      setSettingsError(String(error));
    } finally {
      setSaving(false);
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
        <div className="card" style={{ marginTop: '16px', borderColor: 'var(--color-danger)' }}>
          <div className="card-content" style={{ color: 'var(--color-danger)' }}>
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
              <p role="alert" style={{ color: 'var(--color-danger)', marginBottom: '12px' }}>
                {settingsError}
              </p>
            )}
            {saveMessage && (
              <p role="status" style={{ color: 'var(--color-success)', marginBottom: '12px', overflowWrap: 'anywhere' }}>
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
                  <p style={{ color: 'var(--color-danger)', marginBottom: '12px' }}>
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
