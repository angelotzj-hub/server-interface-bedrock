import { useAppStore } from '../store';
import { invoke } from '@tauri-apps/api/core';
import { Sun, Moon, Globe, Bell, User, Command } from 'lucide-react';

export function TopBar() {
  const { config, updateConfig, activePage, addNotification } = useAppStore();

  const toggleTheme = () => {
    const newTheme = config?.theme === 'dark' ? 'light' : 'dark';
    updateConfig('theme', newTheme);
    void invoke('set_config', { key: 'theme', value: newTheme }).catch((error) => {
      addNotification({
        type: 'error',
        title: 'No se pudo guardar el tema',
        message: String(error),
      });
    });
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
        <button
          className="btn btn-ghost btn-icon"
          onClick={() => window.dispatchEvent(new Event('sbi-open-command-palette'))}
          title="Paleta de comandos (Ctrl+K)"
          aria-label="Abrir paleta de comandos"
        >
          <Command size={20} />
        </button>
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
    performance: 'Rendimiento',
    automation: 'Tareas y webhook',
    permissions: 'Permisos',
    doctor: 'Doctor del servidor',
    statistics: 'Estadísticas',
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
    performance: 'Uso del proceso y ajustes Bedrock',
    automation: 'Avisos y tareas programadas',
    permissions: 'Niveles en permissions.json',
    doctor: 'Diagnóstico de configuración y conectividad',
    statistics: 'Actividad, sesiones y backups',
  };
  return subtitles[page] || '';
}