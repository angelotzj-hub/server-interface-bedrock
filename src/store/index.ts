import { create } from 'zustand';
import { persist } from 'zustand/middleware';
import { invoke } from '@tauri-apps/api/core';
import type {
  AppConfig,
  AddonInfo,
  WorldInfo,
  BackupInfo,
  BackupVerificationResult,
  ConsoleLog,
  ServerStatus,
  PlayitStatus,
  PlayerInfo,
  CurseForgeCategory,
  CurseForgeMod,
  CurseForgeSearchResult,
  PackTestConfig,
  PackTestResult,
  MigrationConfig,
  MigrationResult,
  MigratedAddon,
  InstalledAddon,
  TrashEntry,
  ActivePacksInfo,
  PackOrderResult,
  WorldOperationResult,
  McworldInspection,
} from '../types';

interface AppState {
  // Config
  config: AppConfig | null;
  setConfig: (config: AppConfig) => void;
  updateConfig: (key: keyof AppConfig, value: any) => void;
  
  // Server
  serverStatus: ServerStatus;
  setServerStatus: (status: ServerStatus) => void;
  startServer: () => Promise<void>;
  stopServer: () => Promise<void>;
  restartServer: () => Promise<void>;
  
  // Playit
  playitStatus: PlayitStatus;
  setPlayitStatus: (status: PlayitStatus) => void;
  startPlayit: () => Promise<void>;
  stopPlayit: () => Promise<void>;
  detectPlayit: (serverPath: string) => Promise<any>;
  getTunnelInfo: () => Promise<any>;
  updatePlayitConfig: (executablePath: string) => Promise<void>;
  
  // Addons
  addons: AddonInfo[];
  setAddons: (addons: AddonInfo[] | ((prev: AddonInfo[]) => AddonInfo[])) => void;
  installAddon: (filePath: string) => Promise<any>;
  uninstallAddon: (addonId: string, createBackup: boolean) => Promise<boolean>;
  activateAddon: (addonId: string) => Promise<AddonInfo>;
  deactivateAddon: (addonId: string) => Promise<AddonInfo>;
  analyzeAddon: (filePath: string) => Promise<any>;
  importAddonFiles: (filePaths: string[]) => Promise<any[]>;
  checkDependencies: (addonId: string) => Promise<any>;
  scanAddonsDirectory: () => Promise<AddonInfo[]>;

  // Addons realmente instalados en disco (incluye los que no instaló la app)
  installedAddons: InstalledAddon[];
  setInstalledAddons: (addons: InstalledAddon[]) => void;
  listInstalledAddons: () => Promise<InstalledAddon[]>;
  setAddonActive: (uuid: string, addonType: string, active: boolean, worldName?: string) => Promise<boolean>;
  setAddonInternal: (uuid: string, folderName: string, internal: boolean) => Promise<boolean>;
  listAddonTrash: () => Promise<TrashEntry[]>;
  restoreAddonTrash: (trashPath: string) => Promise<boolean>;

  // Pack priority (active world)
  activePacks: ActivePacksInfo | null;
  getActivePacks: () => Promise<ActivePacksInfo>;
  moveActivePack: (kind: 'behavior' | 'resource', uuid: string, delta: number) => Promise<PackOrderResult>;
  
  // CurseForge
  curseforgeCategories: CurseForgeCategory[];
  setCurseforgeCategories: (categories: CurseForgeCategory[]) => void;
  curseforgeSearchMods: (query?: string, categoryId?: number, gameVersion?: string, pageSize?: number, index?: number) => Promise<CurseForgeSearchResult>;
  curseforgeGetMod: (modId: number) => Promise<CurseForgeMod>;
  curseforgeDownloadMod: (modId: number, fileId: number) => Promise<any>;
  
  // Pack Test Environment
  createPackTestEnvironment: (config: PackTestConfig) => Promise<PackTestResult>;
  cleanupPackTestEnvironment: () => Promise<boolean>;
  getPackTestStatus: () => Promise<PackTestResult | null>;

  // Migration
  runAddonMigration: (config: MigrationConfig) => Promise<MigrationResult>;
  previewAddonMigration: (serverPath: string) => Promise<MigratedAddon[]>;

  // Worlds
  worlds: WorldInfo[];
  setWorlds: (worlds: WorldInfo[] | ((prev: WorldInfo[]) => WorldInfo[])) => void;
  activeWorld: WorldInfo | null;
  setActiveWorld: (world: WorldInfo | null) => void;
  createWorldBackup: (worldId: string) => Promise<any>;
  createHoldBackup: (worldId: string) => Promise<BackupInfo>;
  restoreWorldBackup: (backupId: string) => Promise<WorldOperationResult>;
  deleteWorldBackup: (backupId: string) => Promise<boolean>;
  getWorldDetails: (worldId: string) => Promise<any>;
  openWorldFolder: (worldId: string) => Promise<boolean>;
  scanWorlds: () => Promise<WorldInfo[]>;
  setWorldActive: (worldId: string, restart?: boolean) => Promise<WorldOperationResult>;
  importMcworld: (path: string, name: string, mode: string) => Promise<WorldOperationResult>;
  inspectMcworld: (path: string) => Promise<McworldInspection>;
  
  // Backups
  backups: BackupInfo[];
  setBackups: (backups: BackupInfo[] | ((prev: BackupInfo[]) => BackupInfo[])) => void;
  refreshBackups: () => Promise<BackupInfo[]>;
  createBackup: (name: string, backupType: string, sourcePath: string) => Promise<any>;
  restoreBackup: (backupId: string, targetPath?: string) => Promise<WorldOperationResult>;
  deleteBackup: (backupId: string) => Promise<boolean>;
  getBackupDetails: (backupId: string) => Promise<any>;
  verifyBackup: (backupId: string) => Promise<BackupVerificationResult>;
  createFullBackup: () => Promise<any>;
  
  // Console
  consoleLogs: ConsoleLog[];
  setConsoleLogs: (logs: ConsoleLog[] | ((prev: ConsoleLog[]) => ConsoleLog[])) => void;
  addConsoleLog: (log: ConsoleLog) => void;
  clearConsoleLogs: () => Promise<void>;
  sendCommand: (command: string) => Promise<boolean>;
  searchConsoleLogs: (query: string, limit?: number) => Promise<ConsoleLog[]>;
  getConsoleStats: () => Promise<any>;
  
  // Players (reales, parseados del log del servidor)
  players: PlayerInfo[];
  setPlayers: (players: PlayerInfo[]) => void;
  refreshPlayers: () => Promise<void>;
  kickPlayer: (playerName: string) => Promise<boolean>;
  opPlayer: (playerName: string) => Promise<boolean>;
  deopPlayer: (playerName: string) => Promise<boolean>;
  allowlistAdd: (playerName: string) => Promise<boolean>;
  allowlistRemove: (playerName: string) => Promise<boolean>;
  allowlistList: () => Promise<string[]>;
  allowlistReload: () => Promise<boolean>;
  blocklistAdd: (playerName: string) => Promise<boolean>;
  blocklistRemove: (playerName: string) => Promise<boolean>;
  blocklistList: () => Promise<string[]>;
  
  // UI State
  sidebarOpen: boolean;
  toggleSidebar: () => void;
  setSidebarOpen: (open: boolean) => void;
  
  activePage: string;
  setActivePage: (page: string) => void;
  
  isLoading: boolean;
  setIsLoading: (loading: boolean) => void;
  
  notifications: Notification[];
  addNotification: (notification: Omit<Notification, 'id'>) => void;
  removeNotification: (id: string) => void;
  
  // Settings
  selectServerDirectory: () => Promise<string | null>;
  selectFile: (filterName?: string, filterExtensions?: string, title?: string) => Promise<string | null>;
  selectAddonFiles: () => Promise<string[]>;
  selectDirectory: (title?: string) => Promise<string | null>;
  selectServerExecutable: () => Promise<string | null>;
  selectServerProperties: () => Promise<string | null>;
  selectPlayitExecutable: () => Promise<string | null>;
  selectBackupFile: () => Promise<string | null>;
  selectMcworldFile: () => Promise<string | null>;
  selectWorldDirectory: () => Promise<string | null>;
  updateServerConfig: (config: any) => Promise<void>;
  getAddonsDirectory: () => Promise<string>;
  getMigrationBackupDir: () => Promise<string>;
  getDesktopPath: () => Promise<string>;
}

interface Notification {
  id: string;
  type: 'info' | 'success' | 'warning' | 'error';
  title: string;
  message: string;
  duration?: number;
}

const invokeAction = <T,>(command: string, args?: any): Promise<T> =>
  invoke<T>(command, args);

const reportServerActionError = (
  action: string,
  error: unknown,
  currentStatus: ServerStatus,
  setServerStatus: (status: ServerStatus) => void,
  addNotification: AppState['addNotification'],
) => {
  const message = error instanceof Error ? error.message : String(error);
  setServerStatus({
    ...currentStatus,
    server_state: 'Error',
    last_error: message,
    error_hint: message,
  });
  addNotification({
    type: 'error',
    title: `Error al ${action} el servidor`,
    message,
  });
};

export const useAppStore = create<AppState>()(
  persist(
    (set, get) => ({
      // Config
      config: null,
      setConfig: (config) => set({ config }),
      updateConfig: (key, value) =>
        set((state) => ({
          config: state.config ? { ...state.config, [key]: value } : null,
        })),
      
      // Server
      serverStatus: {
        is_running: false,
        players_online: 0,
        max_players: 0,
        server_state: 'Detenido',
        server_started: false,
        process_alive: false,
        port_responding: false,
        last_lines: [],
      },
      setServerStatus: (status) => set({ serverStatus: status }),
      startServer: async () => {
        set((state) => ({
          serverStatus: {
            ...state.serverStatus,
            server_state: 'Iniciando',
            last_error: undefined,
            error_hint: undefined,
          },
        }));
        try {
          await invokeAction('start_server');
          const status = await invokeAction<ServerStatus>('get_server_status');
          set({ serverStatus: status });
        } catch (error) {
          const message = error instanceof Error ? error.message : String(error);
          try {
            const status = await invokeAction<ServerStatus>('get_server_status');
            set({
              serverStatus: {
                ...status,
                last_error: message,
                error_hint: message,
              },
            });
            get().addNotification({
              type: 'error',
              title: 'Error al iniciar el servidor',
              message,
            });
          } catch (statusError) {
            const current = get();
            reportServerActionError(
              'iniciar',
              `${message}\nNo se pudo actualizar el estado: ${String(statusError)}`,
              current.serverStatus,
              (serverStatus) => set({ serverStatus }),
              current.addNotification,
            );
          }
        }
      },
      stopServer: async () => {
        try {
          await invokeAction('stop_server');
          const status = await invokeAction<ServerStatus>('get_server_status');
          set({ serverStatus: status });
        } catch (error) {
          const current = get();
          reportServerActionError(
            'detener',
            error,
            current.serverStatus,
            (status) => set({ serverStatus: status }),
            current.addNotification,
          );
        }
      },
      restartServer: async () => {
        try {
          await invokeAction('restart_server');
          const status = await invokeAction<ServerStatus>('get_server_status');
          set({ serverStatus: status });
        } catch (error) {
          const current = get();
          reportServerActionError(
            'reiniciar',
            error,
            current.serverStatus,
            (status) => set({ serverStatus: status }),
            current.addNotification,
          );
        }
      },
      
      // Playit
      playitStatus: {
        is_running: false,
        is_authenticated: false,
        tunnel_state: 'No detectado',
        last_lines: [],
        executable_detected: false,
        process_started: false,
        agent_linked: false,
        tunnel_connected: false,
        tunnel_count: 0,
      },
      setPlayitStatus: (status) => set({ playitStatus: status }),
      startPlayit: async () => {
        await invokeAction('start_playit');
        const status = await invokeAction<PlayitStatus>('get_playit_status');
        set({ playitStatus: status });
      },
      stopPlayit: async () => {
        await invokeAction('stop_playit');
        const status = await invokeAction<PlayitStatus>('get_playit_status');
        set({ playitStatus: status });
      },
      detectPlayit: async (serverPath: string) => {
        return await invokeAction('detect_playit', { serverPath });
      },
      getTunnelInfo: async () => {
        return await invokeAction('get_tunnel_info');
      },
      updatePlayitConfig: async (executablePath: string) => {
        await invokeAction('update_playit_config_cmd', { executablePath });
      },
      
      // Addons
      addons: [] as AddonInfo[],
      setAddons: (addons: AddonInfo[] | ((prev: AddonInfo[]) => AddonInfo[])) => set((state) => ({ 
        addons: typeof addons === 'function' ? addons(state.addons) : addons 
      })),
      installAddon: async (filePath: string) => {
        return await invokeAction('install_addon', { filePath });
      },
      uninstallAddon: async (addonId: string, createBackup: boolean) => {
        return await invokeAction<boolean>('uninstall_addon', { addonId, createBackup });
      },
      activateAddon: async (addonId: string) => {
        return await invokeAction<AddonInfo>('activate_addon', { addonId });
      },
      deactivateAddon: async (addonId: string) => {
        return await invokeAction<AddonInfo>('deactivate_addon', { addonId });
      },
      analyzeAddon: async (filePath: string) => {
        return await invokeAction('analyze_addon', { filePath });
      },
      importAddonFiles: async (filePaths: string[]) => {
        return await invokeAction<any[]>('import_addon_files', { filePaths });
      },
      checkDependencies: async (addonId: string) => {
        return await invokeAction('check_dependencies', { addonId });
      },
      scanAddonsDirectory: async () => {
        return await invokeAction<AddonInfo[]>('scan_addons_directory');
      },
      activePacks: null as ActivePacksInfo | null,
      installedAddons: [] as InstalledAddon[],
      setInstalledAddons: (installedAddons: InstalledAddon[]) => set({ installedAddons }),
      listInstalledAddons: async () => {
        const list = await invokeAction<InstalledAddon[]>('list_installed_addons');
        set({ installedAddons: list });
        return list;
      },
      getActivePacks: async () => {
        const info = await invokeAction<ActivePacksInfo>('get_active_packs_cmd');
        set({ activePacks: info });
        return info;
      },
      moveActivePack: async (kind: 'behavior' | 'resource', uuid: string, delta: number) => {
        const result = await invokeAction<PackOrderResult>('move_active_pack_cmd', {
          kind,
          uuid,
          delta,
        });
        set({
          activePacks: {
            world: result.world,
            behavior: result.behavior,
            resource: result.resource,
          },
        });
        return result;
      },
      setAddonInternal: async (uuid: string, folderName: string, internal: boolean) => {
        return await invokeAction<boolean>('set_addon_classification_cmd', {
          uuid,
          folderName,
          internal,
        });
      },
      setAddonActive: async (uuid: string, addonType: string, active: boolean, worldName?: string) => {
        return await invokeAction<boolean>('set_addon_active_cmd', {
          uuid,
          addonType,
          active,
          worldName: worldName ?? null,
        });
      },
      listAddonTrash: async () => {
        return await invokeAction<TrashEntry[]>('list_addon_trash_cmd');
      },
      restoreAddonTrash: async (trashPath: string) => {
        return await invokeAction<boolean>('restore_addon_trash_cmd', { trashPath });
      },
      
      // CurseForge
      curseforgeCategories: [] as CurseForgeCategory[],
      setCurseforgeCategories: (categories: CurseForgeCategory[]) => set({ curseforgeCategories: categories }),
      curseforgeSearchMods: async (query?: string, categoryId?: number, gameVersion?: string, pageSize?: number, index?: number) => {
        return await invokeAction<CurseForgeSearchResult>('curseforge_search_mods', {
          query,
          categoryId,
          gameVersion,
          pageSize,
          index,
        });
      },
      curseforgeGetMod: async (modId: number) => {
        return await invokeAction<CurseForgeMod>('curseforge_get_mod', { modId });
      },
      curseforgeDownloadMod: async (modId: number, fileId: number) => {
        return await invokeAction('curseforge_download_mod', { modId, fileId });
      },
      
      // Pack Test Environment
      createPackTestEnvironment: async (config: PackTestConfig) => {
        return await invokeAction<PackTestResult>('create_pack_test_environment', { config });
      },
      cleanupPackTestEnvironment: async () => {
        return await invokeAction<boolean>('cleanup_pack_test_environment');
      },
      getPackTestStatus: async () => {
        return await invokeAction<PackTestResult | null>('get_pack_test_status');
      },
      
      // Migration
      runAddonMigration: async (config: MigrationConfig) => {
        return await invokeAction<MigrationResult>('run_addon_migration', { config });
      },
      previewAddonMigration: async (serverPath: string) => {
        return await invokeAction<MigratedAddon[]>('preview_addon_migration', { serverPath });
      },
      
      // Worlds
      worlds: [] as WorldInfo[],
      setWorlds: (worlds: WorldInfo[] | ((prev: WorldInfo[]) => WorldInfo[])) => set((state) => ({ 
        worlds: typeof worlds === 'function' ? worlds(state.worlds) : worlds 
      })),
      activeWorld: null,
      setActiveWorld: (world) => set({ activeWorld: world }),
      createWorldBackup: async (worldId: string) => {
        return await invokeAction('create_world_backup', { worldId });
      },
      createHoldBackup: async (worldId: string) => {
        return await invokeAction<BackupInfo>('create_hold_backup', { worldId });
      },
      restoreWorldBackup: async (backupId: string) => {
        return await invokeAction<WorldOperationResult>('restore_world_backup', { backupId });
      },
      deleteWorldBackup: async (backupId: string) => {
        return await invokeAction<boolean>('delete_world_backup', { backupId });
      },
      getWorldDetails: async (worldId: string) => {
        return await invokeAction('get_world_details', { worldId });
      },
      openWorldFolder: async (worldId: string) => {
        return await invokeAction<boolean>('open_world_folder', { worldId });
      },
      scanWorlds: async () => {
        const worlds = await invokeAction<WorldInfo[]>('scan_worlds');
        set({ worlds });
        return worlds;
      },
      setWorldActive: async (worldId: string, restart?: boolean) => {
        return await invokeAction<WorldOperationResult>('set_world_active', { worldId, restart: restart ?? true });
      },
      importMcworld: async (path: string, name: string, mode: string) => {
        return await invokeAction<WorldOperationResult>('import_mcworld', { path, name, mode });
      },
      inspectMcworld: async (path: string) => {
        return await invokeAction<McworldInspection>('inspect_mcworld', { path });
      },
      
      // Backups
      backups: [] as BackupInfo[],
      setBackups: (backups: BackupInfo[] | ((prev: BackupInfo[]) => BackupInfo[])) => set((state) => ({ 
        backups: typeof backups === 'function' ? backups(state.backups) : backups 
      })),
      refreshBackups: async () => {
        const backups = await invokeAction<BackupInfo[]>('list_backups');
        set({ backups });
        return backups;
      },
      createBackup: async (name: string, backupType: string, sourcePath: string) => {
        return await invokeAction('create_backup', { name, backupType, sourcePath });
      },
      restoreBackup: async (backupId: string, targetPath?: string) => {
        return await invokeAction<WorldOperationResult>('restore_backup', { backupId, targetPath });
      },
      deleteBackup: async (backupId: string) => {
        return await invokeAction<boolean>('delete_backup', { backupId });
      },
      getBackupDetails: async (backupId: string) => {
        return await invokeAction('get_backup_details', { backupId });
      },
      verifyBackup: async (backupId: string) => {
        return await invokeAction<BackupVerificationResult>('verify_backup', { backupId });
      },
      createFullBackup: async () => {
        return await invokeAction('create_full_backup');
      },
      
      // Console
      consoleLogs: [] as ConsoleLog[],
      setConsoleLogs: (logs: ConsoleLog[] | ((prev: ConsoleLog[]) => ConsoleLog[])) => set((state) => ({ 
        consoleLogs: typeof logs === 'function' ? logs(state.consoleLogs) : logs 
      })),
      addConsoleLog: (log: ConsoleLog) =>
        set((state) => ({ consoleLogs: [log, ...state.consoleLogs].slice(0, 1000) })),
      clearConsoleLogs: async () => {
        await invokeAction('clear_console');
        set({ consoleLogs: [] });
      },
      sendCommand: async (command: string) => {
        return await invokeAction<boolean>('send_command', { command });
      },
      searchConsoleLogs: async (query: string, limit?: number) => {
        return await invokeAction<ConsoleLog[]>('search_console_logs', { query, limit });
      },
      getConsoleStats: async () => {
        return await invokeAction('get_console_stats');
      },
      
      // Players
      players: [] as PlayerInfo[],
      setPlayers: (players) => set({ players }),
      refreshPlayers: async () => {
        try {
          const list = await invokeAction<PlayerInfo[]>('get_connected_players');
          set({ players: list });
        } catch (error) {
          console.error('Failed to refresh players:', error);
        }
      },
      kickPlayer: async (playerName: string) => {
        return await invokeAction<boolean>('kick_player', { playerName });
      },
      opPlayer: async (playerName: string) => {
        return await invokeAction<boolean>('op_player', { playerName });
      },
      deopPlayer: async (playerName: string) => {
        return await invokeAction<boolean>('deop_player', { playerName });
      },
      allowlistAdd: async (playerName: string) => {
        return await invokeAction<boolean>('allowlist_add', { playerName });
      },
      allowlistRemove: async (playerName: string) => {
        return await invokeAction<boolean>('allowlist_remove', { playerName });
      },
      allowlistList: async () => {
        return await invokeAction<string[]>('allowlist_list');
      },
      allowlistReload: async () => {
        return await invokeAction<boolean>('allowlist_reload');
      },
      blocklistAdd: async (playerName: string) => {
        return await invokeAction<boolean>('blocklist_add', { playerName });
      },
      blocklistRemove: async (playerName: string) => {
        return await invokeAction<boolean>('blocklist_remove', { playerName });
      },
      blocklistList: async () => {
        return await invokeAction<string[]>('blocklist_list');
      },
      
      // UI State
      sidebarOpen: true,
      toggleSidebar: () => set((state) => ({ sidebarOpen: !state.sidebarOpen })),
      setSidebarOpen: (open) => set({ sidebarOpen: open }),
      
      activePage: 'dashboard',
      setActivePage: (page) => set({ activePage: page }),
      
      isLoading: false,
      setIsLoading: (loading) => set({ isLoading: loading }),
      
      notifications: [],
      addNotification: (notification) =>
        set((state) => ({
          notifications: [
            ...state.notifications,
            { ...notification, id: crypto.randomUUID() },
          ],
        })),
      removeNotification: (id) =>
        set((state) => ({
          notifications: state.notifications.filter((n) => n.id !== id),
        })),
      
      // Settings
      selectServerDirectory: async () => {
        return await invokeAction<string | null>('select_server_directory');
      },
      selectFile: async (filterName?: string, filterExtensions?: string, title?: string) => {
        return await invokeAction<string | null>('select_file', { filterName, filterExtensions, title });
      },
      selectAddonFiles: async () => {
        return await invokeAction<string[]>('select_addon_files');
      },
      selectDirectory: async (title?: string) => {
        return await invokeAction<string | null>('select_directory', { title });
      },
      selectServerExecutable: async () => {
        return await invokeAction<string | null>('select_server_executable');
      },
      selectServerProperties: async () => {
        return await invokeAction<string | null>('select_server_properties');
      },
      selectPlayitExecutable: async () => {
        return await invokeAction<string | null>('select_playit_executable');
      },
      selectBackupFile: async () => {
        return await invokeAction<string | null>('select_backup_file');
      },
      selectMcworldFile: async () => {
        return await invokeAction<string | null>('select_mcworld_file');
      },
      selectWorldDirectory: async () => {
        return await invokeAction<string | null>('select_world_directory');
      },
      updateServerConfig: async (config: any) => {
        await invokeAction('update_server_config_cmd', { config });
      },
      getAddonsDirectory: async () => {
        return await invokeAction<string>('get_addons_directory');
      },
      getMigrationBackupDir: async () => {
        return await invokeAction<string>('get_migration_backup_dir');
      },
      getDesktopPath: async () => {
        return await invokeAction<string>('get_desktop_path');
      },
    }),
    {
      name: 'server-bedrock-interface-storage',
      partialize: (state) => ({
        config: state.config,
        sidebarOpen: state.sidebarOpen,
        activePage: state.activePage,
      }),
    }
  )
);