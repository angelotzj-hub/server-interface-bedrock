import { useAppStore } from '../store';
import { 
  Home, Package, Globe, Users, Terminal, Server, Database, Settings, ShoppingBag, FlaskConical, ArrowRight, Gauge, CalendarClock, ShieldCheck, Stethoscope, BarChart3
} from 'lucide-react';

const navItems = [
  { id: 'dashboard', icon: Home, label: 'Inicio' },
  { id: 'performance', icon: Gauge, label: 'Rendimiento' },
  { id: 'automation', icon: CalendarClock, label: 'Tareas y webhook' },
  { id: 'permissions', icon: ShieldCheck, label: 'Permisos' },
  { id: 'doctor', icon: Stethoscope, label: 'Doctor' },
  { id: 'statistics', icon: BarChart3, label: 'Estadísticas' },
  { id: 'addons', icon: Package, label: 'Addons' },
  { id: 'curseforge', icon: ShoppingBag, label: 'CurseForge' },
  { id: 'packtest', icon: FlaskConical, label: 'Prueba de Packs' },
  { id: 'migration', icon: ArrowRight, label: 'Migración' },
  { id: 'worlds', icon: Globe, label: 'Mundos' },
  { id: 'players', icon: Users, label: 'Jugadores' },
  { id: 'console', icon: Terminal, label: 'Consola' },
  { id: 'playit', icon: Server, label: 'Playit' },
  { id: 'backups', icon: Database, label: 'Backups' },
  { id: 'settings', icon: Settings, label: 'Configuración' },
];

export function Sidebar() {
  const { activePage, setActivePage, serverStatus, playitStatus } = useAppStore();

  return (
    <aside className="sidebar">
      <div className="sidebar-header">
        <div className="sidebar-logo">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
            <path d="M12 2L2 7l10 5 10-5-10-5z" />
            <path d="M2 17l10 5 10-5" />
            <path d="M2 12l10 5 10-5" />
          </svg>
        </div>
        <span className="sidebar-title">SERVER BEDROCK INTERFACE</span>
      </div>
      
      <nav className="sidebar-nav">
        <div className="nav-section">
          <span className="nav-section-title">Principal</span>
          {navItems.map((item) => (
            <button
              key={item.id}
              className={`nav-item ${activePage === item.id ? 'active' : ''}`}
              onClick={() => setActivePage(item.id)}
            >
              <item.icon size={20} />
              <span>{item.label}</span>
            </button>
          ))}
        </div>
      </nav>
      
      <div className="sidebar-footer">
        <div className="server-status-indicator">
          <div className={`status-dot ${serverStatus.is_running ? 'running' : 'stopped'}`} />
          <span className="status-text">
            {serverStatus.is_running ? 'Servidor ejecutándose' : 'Servidor detenido'}
          </span>
        </div>
        <div className="server-status-indicator" style={{ marginTop: '8px' }}>
          <div className={`status-dot ${playitStatus.is_running ? 'running' : 'stopped'}`} />
          <span className="status-text">
            {playitStatus.is_running ? 'Playit conectado' : 'Playit desconectado'}
          </span>
        </div>
      </div>
    </aside>
  );
}