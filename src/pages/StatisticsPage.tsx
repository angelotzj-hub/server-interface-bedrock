import { useCallback, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { RefreshCw } from 'lucide-react';

interface ActivityEntry {
  id: number;
  actor: string;
  action: string;
  result: string;
  detail: string;
  created_at: string;
}

interface ServerStatistics {
  uptime_seconds: number;
  peak_players: number;
  backups: number;
  crashes: number;
  players: Array<{ name: string; xuid: string | null; seconds: number }>;
  daily: Array<{ day: string; events: number; backups: number; crashes: number }>;
}

interface CrashReportSummary {
  path: string;
  occurred_at: string;
  exit_code: number;
  process_metrics: { cpu_percent: number; memory_bytes: number } | null;
  last_lines: string[];
}

function formatDuration(seconds: number): string {
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  return days > 0 ? `${days} d ${hours} h` : `${hours} h ${minutes} min`;
}

export function StatisticsPage() {
  const [statistics, setStatistics] = useState<ServerStatistics | null>(null);
  const [activity, setActivity] = useState<ActivityEntry[]>([]);
  const [crashes, setCrashes] = useState<CrashReportSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');

  const refresh = useCallback(async () => {
    setLoading(true);
    setError('');
    try {
      const [stats, events, reports] = await Promise.all([
        invoke<ServerStatistics>('get_server_statistics'),
        invoke<ActivityEntry[]>('get_activity_log', { limit: 200 }),
        invoke<CrashReportSummary[]>('get_recent_crash_reports'),
      ]);
      setStatistics(stats);
      setActivity(events);
      setCrashes(reports);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 16, marginBottom: 24 }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: 700, marginBottom: 4 }}>Estadísticas y actividad</h2>
          <p style={{ color: 'var(--text-secondary)' }}>Métricas acumuladas y auditoría local de esta instalación.</p>
        </div>
        <button className="btn btn-secondary" onClick={() => void refresh()} disabled={loading}>
          <RefreshCw size={16} className={loading ? 'animate-spin' : ''} />Actualizar
        </button>
      </div>

      {error && <p role="alert" style={{ color: 'var(--status-stopped)', marginBottom: 16 }}>{error}</p>}

      {statistics && (
        <>
          <div className="stats-grid" style={{ marginBottom: 20 }}>
            <div className="stat-card"><span>Uptime acumulado</span><strong>{formatDuration(statistics.uptime_seconds)}</strong></div>
            <div className="stat-card"><span>Pico de jugadores</span><strong>{statistics.peak_players}</strong></div>
            <div className="stat-card"><span>Backups completados</span><strong>{statistics.backups}</strong></div>
            <div className="stat-card"><span>Caídas registradas</span><strong>{statistics.crashes}</strong></div>
          </div>

          <section className="card" style={{ marginBottom: 20 }}>
            <div className="card-header"><h2 className="card-title">Tiempo por jugador</h2></div>
            <div className="card-content table-container">
              <table className="table">
                <thead><tr><th>Jugador</th><th>XUID</th><th>Tiempo registrado</th></tr></thead>
                <tbody>
                  {statistics.players.length === 0
                    ? <tr><td colSpan={3} style={{ textAlign: 'center', padding: 20 }}>Aún no hay sesiones de jugadores registradas.</td></tr>
                    : statistics.players.map((player) => (
                      <tr key={player.xuid || player.name}>
                        <td>{player.name}</td>
                        <td><code>{player.xuid || 'No disponible'}</code></td>
                        <td>{formatDuration(player.seconds)}</td>
                      </tr>
                    ))}
                </tbody>
              </table>
            </div>
          </section>

          <section className="card" style={{ marginBottom: 20 }}>
            <div className="card-header"><h2 className="card-title">Actividad por día (últimos 7 días)</h2></div>
            <div className="card-content table-container">
              <table className="table">
                <thead><tr><th>Fecha</th><th>Eventos</th><th>Backups</th><th>Caídas</th></tr></thead>
                <tbody>
                  {statistics.daily.length === 0
                    ? <tr><td colSpan={4} style={{ textAlign: 'center', padding: 20 }}>Aún no hay actividad registrada.</td></tr>
                    : statistics.daily.map((day) => (
                      <tr key={day.day}><td>{day.day}</td><td>{day.events}</td><td>{day.backups}</td><td>{day.crashes}</td></tr>
                    ))}
                </tbody>
              </table>
            </div>
          </section>
        </>
      )}

      <section className="card" style={{ marginBottom: 20 }}>
        <div className="card-header"><h2 className="card-title">Reportes de caídas</h2><span>{crashes.length}</span></div>
        <div className="card-content">
          {crashes.length === 0
            ? <p style={{ color: 'var(--text-secondary)' }}>No hay reportes de caídas guardados.</p>
            : crashes.map((crash) => (
              <details key={crash.path} style={{ marginBottom: 12 }}>
                <summary>{new Date(crash.occurred_at).toLocaleString()} — código {crash.exit_code}</summary>
                <p style={{ overflowWrap: 'anywhere', color: 'var(--text-muted)' }}>{crash.path}</p>
                <p style={{ color: 'var(--text-secondary)' }}>
                  {crash.process_metrics
                    ? `CPU ${crash.process_metrics.cpu_percent.toFixed(1)}%; RAM ${(crash.process_metrics.memory_bytes / 1048576).toFixed(1)} MiB`
                    : 'CPU/RAM del proceso no disponibles en el último muestreo.'}
                </p>
                <pre style={{ maxHeight: 240, overflow: 'auto', whiteSpace: 'pre-wrap' }}>{crash.last_lines.join('\n')}</pre>
              </details>
            ))}
        </div>
      </section>

      <section className="card">
        <div className="card-header"><h2 className="card-title">Registro de actividad</h2><span>{activity.length} eventos</span></div>
        <div className="card-content table-container">
          <table className="table">
            <thead><tr><th>Hora</th><th>Actor</th><th>Acción</th><th>Resultado</th><th>Detalle</th></tr></thead>
            <tbody>
              {activity.length === 0
                ? <tr><td colSpan={5} style={{ textAlign: 'center', padding: 20 }}>No hay eventos registrados todavía.</td></tr>
                : activity.map((item) => (
                  <tr key={item.id}>
                    <td>{new Date(`${item.created_at.replace(' ', 'T')}Z`).toLocaleString()}</td>
                    <td>{item.actor}</td><td>{item.action}</td><td>{item.result}</td><td>{item.detail}</td>
                  </tr>
                ))}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
}
