import { useAppStore } from '../store';
import { Sun, Moon, Globe, Bell, User } from 'lucide-react';

export function TopBar() {
  const { config, updateConfig, activePage } = useAppStore();

  const toggleTheme = () => {
    const newTheme = config?.theme === 'dark' ? 'light' : 'dark';
    updateConfig('theme', newTheme);
  };

  return (
    <header className="top-bar">
      <div className="top-bar-left">
        <div>
          <h1 className="page-title">
            {getPageTitle(activePage)}
            <small>{getPageSubtitle(activePage)}</small>
          </h1>
        </div>
      </div>
      
      <div className="top-bar-right">
        <button className="btn btn-ghost btn-icon" onClick={toggleTheme} title="Cambiar tema">
          {config?.theme === 'dark' ? <Sun size={20} /> : <Moon size={20} />}
        </button>
        
        <button className="btn btn-ghost btn-icon" title="Idioma">
          <Globe size={20} />
        </button>
        
        <button className="btn btn-ghost btn-icon" title="Notificaciones">
          <Bell size={20} />
        </button>
        
        <div className="btn btn-ghost">
          <User size={20} />
        </div>
      </div>
    </header>
  );
}

function getPageTitle(page: string): string {
  const titles: Record<string, string> = {
    dashboard: 'Dashboard',
    addons: 'Addons',
    worlds: 'Mundos',
    players: 'Jugadores',
    console: 'Consola',
    playit: 'Playit',
    backups: 'Backups',
    settings: 'Configuración',
  };
  return titles[page] || 'Dashboard';
}

function getPageSubtitle(page: string): string {
  const subtitles: Record<string, string> = {
    dashboard: 'Visión general del servidor',
    addons: 'Gestión de addons y packs',
    worlds: 'Administración de mundos',
    players: 'Jugadores conectados',
    console: 'Consola del servidor',
    playit: 'Túneles Playit.gg',
    backups: 'Copias de seguridad',
    settings: 'Ajustes de la aplicación',
  };
  return subtitles[page] || '';
}