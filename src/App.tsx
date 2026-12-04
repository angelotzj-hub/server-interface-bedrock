import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useAppStore } from './store';
import { Sidebar } from './components/Sidebar';
import { TopBar } from './components/TopBar';
import { Dashboard } from './pages/Dashboard';
import { AddonsPage } from './pages/AddonsPage';
import { WorldsPage } from './pages/WorldsPage';
import { PlayersPage } from './pages/PlayersPage';
import { ConsolePage } from './pages/ConsolePage';
import { PlayitPage } from './pages/PlayitPage';
import { BackupsPage } from './pages/BackupsPage';
import { SettingsPage } from './pages/SettingsPage';
import { CurseForgePage } from './pages/CurseForgePage';
import { PackTestPage } from './pages/PackTestPage';
import { MigrationPage } from './pages/MigrationPage';
import { PerformancePage } from './pages/PerformancePage';
import { ToastContainer } from './components/ToastContainer';
import { CommandPalette } from './components/CommandPalette';
import { AutomationPage } from './pages/AutomationPage';
import { PlayerPermissionsPage } from './pages/PlayerPermissionsPage';
import { DoctorPage } from './pages/DoctorPage';
import { FirstRunWizard } from './components/FirstRunWizard';
import { StatisticsPage } from './pages/StatisticsPage';
import type { AppConfig, ServerStatus, PlayitStatus, AddonInfo, WorldInfo, BackupInfo, ConsoleLog } from './types';
import './styles/globals.css';

function App() {
  const [setupWizardOpen, setSetupWizardOpen] = useState(false);
  const {
    config,
    setConfig,
    setServerStatus,
    setPlayitStatus,
    setAddons,
    setWorlds,
    setBackups,
    setConsoleLogs,
    setPlayers,
    removeNotification,
    addNotification,
  } = useAppStore();

  useEffect(() => {
    document.documentElement.dataset.theme = config?.theme === 'light' ? 'light' : 'dark';
    const storedFontSize = Number(localStorage.getItem('console-font-size'));
    if (Number.isFinite(storedFontSize) && storedFontSize >= 10 && storedFontSize <= 20) {
      document.documentElement.style.setProperty('--console-font-size', `${storedFontSize}px`);
    }
  }, [config?.theme]);

  useEffect(() => {
    const openWizard = () => setSetupWizardOpen(true);
    window.addEventListener('sbi-open-setup-wizard', openWizard);
    return () => window.removeEventListener('sbi-open-setup-wizard', openWizard);
  }, []);

  // Initialize app data
  useEffect(() => {
    const initApp = async () => {
      try {
        await invoke<boolean>('start_automation_scheduler');
        const appConfig = await invoke<AppConfig>('get_config');
        setConfig(appConfig);
        
        // Load initial data
        const [serverStatusData, playitStatusData, addonsData, worldsData, backupsData, logsData] = await Promise.all([
          invoke<ServerStatus>('get_server_status'),
          invoke<PlayitStatus>('get_playit_status'),
          invoke<AddonInfo[]>('list_addons'),
          invoke<WorldInfo[]>('list_worlds'),
          invoke<BackupInfo[]>('list_backups'),
          invoke<ConsoleLog[]>('get_console_logs', { limit: 100 }),
        ]);
        
        setServerStatus(serverStatusData);
        setPlayitStatus(playitStatusData);
        setAddons(addonsData);
        setWorlds(worldsData);
        setBackups(backupsData);
        setConsoleLogs(logsData);

        try {
          setWorlds(await invoke<WorldInfo[]>('scan_worlds'));
        } catch (error) {
          console.error('Failed to synchronize worlds:', error);
          addNotification({
            type: 'warning',
            title: 'No se pudieron sincronizar los mundos',
            message: error instanceof Error ? error.message : String(error),
          });
        }
      } catch (error) {
        console.error('Failed to initialize app:', error);
        addNotification({
          type: 'error',
          title: 'Error de inicialización',
          message: 'No se pudo cargar la configuración inicial',
        });
      }
    };
    
    initApp();
  }, [setConfig, setServerStatus, setPlayitStatus, setAddons, setWorlds, setBackups, setConsoleLogs, addNotification]);

  // Listen for real-time events
  useEffect(() => {
    const unlistens: (() => void)[] = [];
    
    const setupListeners = async () => {
      unlistens.push(await listen('server-log', (event) => {
        const log: ConsoleLog = {
          id: Date.now(),
          timestamp: new Date().toISOString(),
          level: 'output',
          source: 'server',
          message: event.payload as string,
          raw_line: event.payload as string,
        };
        setConsoleLogs((prev: ConsoleLog[]) => [log, ...prev].slice(0, 1000));
      }));
      
      unlistens.push(await listen('playit-log', (event) => {
        const log: ConsoleLog = {
          id: Date.now(),
          timestamp: new Date().toISOString(),
          level: 'output',
          source: 'playit',
          message: event.payload as string,
          raw_line: event.payload as string,
        };
        setConsoleLogs((prev: ConsoleLog[]) => [log, ...prev].slice(0, 1000));
      }));
      
      unlistens.push(await listen('server-stopped', () => {
        invoke<ServerStatus>('get_server_status').then(setServerStatus);
      }));
      
      unlistens.push(await listen('playit-stopped', () => {
        invoke<PlayitStatus>('get_playit_status').then(setPlayitStatus);
      }));
      
      unlistens.push(await listen('addon-installed', (event) => {
        setAddons((prev: AddonInfo[]) => [...prev, event.payload as AddonInfo]);
        addNotification({
          type: 'success',
          title: 'Addon instalado',
          message: (event.payload as AddonInfo).name,
        });
      }));
      
      unlistens.push(await listen('addon-uninstalled', (event) => {
        setAddons((prev: AddonInfo[]) => prev.filter(a => a.id !== event.payload));
        addNotification({
          type: 'info',
          title: 'Addon desinstalado',
          message: 'El addon ha sido eliminado',
        });
      }));
      
      unlistens.push(await listen('addon-activated', (event) => {
        setAddons((prev: AddonInfo[]) => prev.map(a => a.id === (event.payload as AddonInfo).id ? event.payload as AddonInfo : a));
      }));
      
      unlistens.push(await listen('addon-deactivated', (event) => {
        setAddons((prev: AddonInfo[]) => prev.map(a => a.id === (event.payload as AddonInfo).id ? event.payload as AddonInfo : a));
      }));
      
      unlistens.push(await listen('backup-completed', () => {
        invoke<BackupInfo[]>('list_backups').then(setBackups);
        addNotification({
          type: 'success',
          title: 'Backup completado',
          message: 'La copia de seguridad se ha creado correctamente',
        });
      }));
      
      unlistens.push(await listen('backup-failed', (event) => {
        addNotification({
          type: 'error',
          title: 'Error en backup',
          message: event.payload as string,
        });
      }));

      unlistens.push(await listen('activity-log-error', (event) => {
        addNotification({
          type: 'warning',
          title: 'Auditoría incompleta',
          message: event.payload as string,
        });
      }));

      unlistens.push(await listen('automation-webhook-error', (event) => {
        addNotification({
          type: 'warning',
          title: 'No se pudo enviar el webhook',
          message: event.payload as string,
        });
      }));

      unlistens.push(await listen('automation-task-error', (event) => {
        addNotification({
          type: 'error',
          title: 'Error del programador',
          message: event.payload as string,
        });
      }));
      
      unlistens.push(await listen('world-restored', () => {
        invoke<WorldInfo[]>('list_worlds').then(setWorlds);
        addNotification({
          type: 'success',
          title: 'Mundo restaurado',
          message: 'El mundo se ha restaurado correctamente',
        });
      }));
    };
    
    setupListeners();
    
    return () => {
      unlistens.forEach(unlisten => unlisten());
    };
  }, [setServerStatus, setPlayitStatus, setConsoleLogs, setAddons, setBackups, setWorlds, setPlayers, addNotification]);

  // Auto-refresh status
  useEffect(() => {
    const config = useAppStore.getState().config;
    const interval = setInterval(async () => {
      try {
        const [serverStatusData, playitStatusData] = await Promise.all([
          invoke<ServerStatus>('get_server_status'),
          invoke<PlayitStatus>('get_playit_status'),
        ]);
        setServerStatus(serverStatusData);
        setPlayitStatus(playitStatusData);
      } catch (error) {
        console.error('Failed to refresh status:', error);
      }
    }, config?.auto_refresh_interval || 5000);
    
    return () => clearInterval(interval);
  }, [setServerStatus, setPlayitStatus]);

  const renderPage = () => {
    const { activePage } = useAppStore.getState();
    switch (activePage) {
      case 'dashboard':
        return <Dashboard />;
      case 'performance':
        return <PerformancePage />;
      case 'automation':
        return <AutomationPage />;
      case 'permissions':
        return <PlayerPermissionsPage />;
      case 'doctor':
        return <DoctorPage />;
      case 'statistics':
        return <StatisticsPage />;
      case 'addons':
        return <AddonsPage />;
      case 'worlds':
        return <WorldsPage />;
      case 'players':
        return <PlayersPage />;
      case 'console':
        return <ConsolePage />;
      case 'playit':
        return <PlayitPage />;
      case 'backups':
        return <BackupsPage />;
      case 'settings':
        return <SettingsPage />;
      case 'curseforge':
        return <CurseForgePage />;
      case 'packtest':
        return <PackTestPage />;
      case 'migration':
        return <MigrationPage />;
      default:
        return <Dashboard />;
    }
  };

  return (
    <div className="app">
      <Sidebar />
      <FirstRunWizard
        forceOpen={setupWizardOpen}
        onDismiss={() => setSetupWizardOpen(false)}
        onComplete={() => setSetupWizardOpen(false)}
      />
      <div className="main-content">
        <TopBar />
        <main className="page-content">
          {renderPage()}
        </main>
      </div>
      <ToastContainer notifications={useAppStore.getState().notifications} onRemove={removeNotification} />
      <CommandPalette />
    </div>
  );
}

export default App;