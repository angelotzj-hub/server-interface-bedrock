import { useAppStore } from '../store';
import { 
  Server, Activity, Users, Package, HardDrive, Clock, 
  Play, Square, RotateCcw, Monitor, ExternalLink,
  Wifi, Info, Globe
} from 'lucide-react';
import { formatBytes } from '../utils/helpers';

export function Dashboard() {
  const { 
    serverStatus, playitStatus, addons, worlds,
    startServer, stopServer, restartServer,
    setActivePage
  } = useAppStore();
  
  const activeWorld = worlds.find(w => w.is_active);
  const activeAddons = addons.filter(a => a.is_active).length;
  const totalAddons = addons.length;
  const serverTransitioning = ['Iniciando', 'Deteniéndose'].includes(serverStatus.server_state);
  
  const stats = [
    {
      label: 'Estado del Servidor',
      value: serverStatus.server_state || 'Detenido',
      icon: Server,
      color: serverStatus.server_state === 'En ejecución' ? 'green' as const : 'orange' as const,
      trend: serverStatus.is_running && serverStatus.pid
        ? { value: `PID: ${serverStatus.pid}`, positive: true }
        : undefined,
    },
    {
      label: 'Estado de Playit',
      value: playitStatus.tunnel_state || 'No detectado',
      icon: Wifi,
      color: playitStatus.tunnel_connected ? 'green' as const : 'cyan' as const,
      trend: playitStatus.public_address
        ? { value: playitStatus.public_address, positive: playitStatus.tunnel_connected }
        : undefined,
    },
    {
      label: 'Jugadores Conectados',
      value: `${serverStatus.players_online} / ${serverStatus.max_players}`,
      icon: Users,
      color: 'purple' as const,
    },
    {
      label: 'Mundo Activo',
      value: activeWorld?.name || 'Ninguno',
      icon: Globe,
      color: 'orange' as const,
    },
    {
      label: 'Addons Instalados',
      value: `${totalAddons} (${activeAddons} activos)`,
      icon: Package,
      color: 'cyan' as const,
    },
    {
      label: 'Tiempo de Actividad',
      value: serverStatus.uptime || 'N/A',
      icon: Clock,
      color: 'purple' as const,
    },
  ];

  return (
    <div>
      {/* Stats Grid */}
      <div className="stats-grid">
        {stats.map((stat, index) => (
          <div key={index} className="stat-card">
            <div className={`stat-icon ${stat.color}`}>
              <stat.icon size={24} />
            </div>
            <div className="stat-content">
              <div className="stat-value">{stat.value}</div>
              <div className="stat-label">{stat.label}</div>
              {stat.trend && (
                <div className={`stat-change ${stat.trend.positive ? 'positive' : 'negative'}`}>
                  {stat.trend.value}
                </div>
              )}
            </div>
          </div>
        ))}
      </div>

      {/* Main Actions */}
      <div className="card">
        <div className="card-header">
          <h2 className="card-title">Acciones Principales</h2>
        </div>
        <div className="card-content">
          <div className="actions-grid">
            <button
              className={`action-btn ${serverStatus.is_running ? '' : 'primary'}`}
              onClick={startServer}
              disabled={serverStatus.is_running || serverTransitioning}
            >
              <Play size={28} />
              <span>INICIAR SERVIDOR</span>
            </button>
            <button
              className={`action-btn ${serverStatus.is_running ? 'primary' : ''}`}
              onClick={stopServer}
              disabled={!serverStatus.is_running}
            >
              <Square size={28} />
              <span>DETENER SERVIDOR</span>
            </button>
            <button
              className="action-btn"
              onClick={restartServer}
              disabled={!serverStatus.is_running}
            >
              <RotateCcw size={28} />
              <span>REINICIAR SERVIDOR</span>
            </button>
            <button className="action-btn" onClick={() => setActivePage('console')}>
              <Monitor size={28} />
              <span>ABRIR CONSOLA</span>
            </button>
          </div>
        </div>
      </div>

      {/* Server Info & Resources */}
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(400px, 1fr))', gap: '24px', marginTop: '24px' }}>
        {/* Server Information */}
        <div className="card">
          <div className="card-header">
            <h2 className="card-title">Información del Servidor</h2>
          </div>
          <div className="card-content">
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: '16px' }}>
              <div>
                <div className="stat-label">Versión</div>
                <div className="stat-value" style={{ fontSize: '1.25rem' }}>{serverStatus.version || 'Desconocida'}</div>
              </div>
              <div>
                <div className="stat-label">PID del Proceso</div>
                <div className="stat-value" style={{ fontSize: '1.25rem' }}>{serverStatus.pid?.toString() || 'N/A'}</div>
              </div>
              <div>
                <div className="stat-label">Memoria</div>
                <div className="stat-value" style={{ fontSize: '1.25rem' }}>
                  {serverStatus.memory_usage ? formatBytes(serverStatus.memory_usage) : 'N/A'}
                </div>
              </div>
              <div>
                <div className="stat-label">CPU</div>
                <div className="stat-value" style={{ fontSize: '1.25rem' }}>
                  {serverStatus.cpu_usage ? `${serverStatus.cpu_usage.toFixed(1)}%` : 'N/A'}
                </div>
              </div>
            </div>
            
            {/* Verificación real del arranque: 3 chequeos */}
            <div style={{ marginTop: '24px', padding: '16px', background: 'var(--glass-bg)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '8px', marginBottom: '12px' }}>
                <Info size={16} style={{ color: 'var(--color-accent-cyan)' }} />
                <span style={{ fontWeight: 500 }}>Verificación de arranque</span>
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: '8px', fontSize: '0.875rem' }}>
                <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                  <span>1. Proceso vivo</span>
                  <span className={`badge ${serverStatus.process_alive ? 'badge-running' : 'badge-stopped'}`}>
                    {serverStatus.process_alive ? 'Sí' : 'No'}
                  </span>
                </div>
                <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                  <span>2. "Server started."</span>
                  <span className={`badge ${serverStatus.server_started ? 'badge-running' : 'badge-stopped'}`}>
                    {serverStatus.server_started ? 'Sí' : 'No'}
                  </span>
                </div>
                <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                  <span>3. Ping RakNet (UDP {serverStatus.port ?? '—'})</span>
                  {serverStatus.transport && serverStatus.transport !== 'raknet' ? (
                    <span className="badge badge-info">No aplica ({serverStatus.transport})</span>
                  ) : (
                    <span className={`badge ${serverStatus.port_responding ? 'badge-running' : 'badge-warning'}`}>
                      {serverStatus.port_responding ? 'Responde' : serverStatus.is_running ? 'Sin respuesta' : 'No comprobado'}
                    </span>
                  )}
                </div>
              </div>
              {serverStatus.error_hint && (
                <p style={{ marginTop: '12px', fontSize: '0.875rem', color: 'var(--status-stopped)' }}>
                  {serverStatus.error_hint}
                </p>
              )}
              {Number.isInteger(serverStatus.exit_code) && (
                <p style={{ marginTop: '12px', fontSize: '0.875rem' }}>
                  Código de salida: {serverStatus.exit_code}
                </p>
              )}
              {(serverStatus.server_state === 'Caído' || serverStatus.server_state === 'Error') && serverStatus.last_lines.length > 0 && (
                <pre style={{ marginTop: '12px', maxHeight: '180px', overflow: 'auto', fontSize: '0.7rem', background: 'var(--color-primary)', padding: '8px', borderRadius: '6px', whiteSpace: 'pre-wrap', wordBreak: 'break-word' }}>
                  {serverStatus.last_lines.slice(-30).join('\n')}
                </pre>
              )}
            </div>
          </div>
        </div>

        {/* Quick Links */}
        <div className="card">
          <div className="card-header">
            <h2 className="card-title">Accesos Rápidos</h2>
          </div>
          <div className="card-content">
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: '12px' }}>
              <button className="btn btn-secondary" style={{ justifyContent: 'flex-start' }} onClick={() => setActivePage('addons')}>
                <Package size={18} />
                <span>Gestionar Addons</span>
              </button>
              <button className="btn btn-secondary" style={{ justifyContent: 'flex-start' }} onClick={() => setActivePage('worlds')}>
                <Globe size={18} />
                <span>Administrar Mundos</span>
              </button>
              <button className="btn btn-secondary" style={{ justifyContent: 'flex-start' }} onClick={() => setActivePage('players')}>
                <Users size={18} />
                <span>Ver Jugadores</span>
              </button>
              <button className="btn btn-secondary" style={{ justifyContent: 'flex-start' }} onClick={() => setActivePage('backups')}>
                <HardDrive size={18} />
                <span>Crear Backup</span>
              </button>
              <button className="btn btn-secondary" style={{ justifyContent: 'flex-start' }} onClick={() => setActivePage('playit')}>
                <Wifi size={18} />
                <span>Configurar Playit</span>
              </button>
              <button className="btn btn-secondary" style={{ justifyContent: 'flex-start' }} onClick={() => setActivePage('settings')}>
                <ExternalLink size={18} />
                <span>Conectar Servidor</span>
              </button>
            </div>
          </div>
        </div>
      </div>

      {/* Recent Activity */}
      <div className="card" style={{ marginTop: '24px' }}>
        <div className="card-header">
          <h2 className="card-title">Actividad Reciente</h2>
        </div>
        <div className="card-content">
          <div className="empty-state" style={{ padding: '48px' }}>
            <Activity size={64} className="empty-state-icon" />
            <h3 className="empty-state-title">Sin actividad reciente</h3>
            <p className="empty-state-text">
              La actividad del servidor aparecerá aquí una vez que inicies el servidor y los jugadores se conecten.
            </p>
          </div>
        </div>
      </div>
    </div>
  );
}