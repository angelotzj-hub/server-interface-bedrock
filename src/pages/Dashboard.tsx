import { useAppStore } from '../store';
import { 
  Server, Activity, Users, Package, HardDrive, Clock, 
  Play, Square, RotateCcw, Monitor, ExternalLink,
  Wifi, Info, Globe
} from 'lucide-react';
import { formatBytes } from '../utils/helpers';

export function Dashboard() {
  const { 
    serverStatus, playitStatus, addons, worlds, config,
    startServer, stopServer, restartServer,
    setActivePage
  } = useAppStore();
  
  const activeWorld = worlds.find(w => w.is_active);
  const activeAddons = addons.filter(a => a.is_active).length;
  const totalAddons = addons.length;
  
  const stats = [
    {
      label: 'Estado del Servidor',
      value: serverStatus.is_running ? 'Ejecutándose' : 'Detenido',
      icon: Server,
      color: 'green' as const,
      trend: serverStatus.is_running ? { value: `PID: ${serverStatus.pid || 'N/A'}`, positive: true } : undefined,
    },
    {
      label: 'Estado de Playit',
      value: playitStatus.is_running ? 'Conectado' : 'Desconectado',
      icon: Wifi,
      color: 'cyan' as const,
      trend: playitStatus.is_running && playitStatus.tunnel_info 
        ? { value: `Túnel: ${playitStatus.tunnel_info.address}`, positive: true } 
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
              disabled={serverStatus.is_running}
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
            
            {config?.show_demo_data && serverStatus.is_running && (
              <div style={{ marginTop: '24px', padding: '16px', background: 'rgba(139, 92, 246, 0.1)', borderRadius: '8px', border: '1px solid rgba(139, 92, 246, 0.2)' }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: '8px', marginBottom: '8px' }}>
                  <Info size={16} style={{ color: 'var(--color-accent-purple)' }} />
                  <span style={{ fontWeight: 500, color: 'var(--color-accent-purple-light)' }}>Modo DEMO</span>
                </div>
                <p style={{ fontSize: '0.875rem', color: 'var(--text-secondary)' }}>
                  Los datos mostrados son simulados para desarrollo. Conecta tu servidor real en Configuración.
                </p>
              </div>
            )}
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