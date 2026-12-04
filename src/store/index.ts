import { create } from 'zustand';
import { persist } from 'zustand/middleware';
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
  listAddonTrash: () => Promise<TrashEntry[]>;
  restoreAddonTrash: (trashPath: string) => Promise<boolean>;
  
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

const invokeAction = async <T,>(command: string, args?: any): Promise<T> => {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(command, args);
};

export const useAppStore = create<AppState>()(
  persist(
    (set) => ({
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
        await invokeAction('start_server');
        const status = await invokeAction<ServerStatus>('get_server_status');
        set({ serverStatus: status });
      },
      stopServer: async () => {
        await invokeAction('stop_server');
        const status = await invokeAction<ServerStatus>('get_server_status');
        set({ serverStatus: status });
      },
      restartServer: async () => {
        await invokeAction('restart_server');
        const status = await invokeAction<ServerStatus>('get_server_status');
        set({ serverStatus: status });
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
        return await invokeAction('detect_playit', { server_path: serverPath });
      },
      getTunnelInfo: async () => {
        return await invokeAction('get_tunnel_info');
      },
      updatePlayitConfig: async (executablePath: string) => {
        await invokeAction('update_playit_config_cmd', { executable_path: executablePath });
      },
      
      // Addons
      addons: [] as AddonInfo[],
      setAddons: (addons: AddonInfo[] | ((prev: AddonInfo[]) => AddonInfo[])) => set((state) => ({ 
        addons: typeof addons === 'function' ? addons(state.addons) : addons 
      })),
      installAddon: async (filePath: string) => {
        return await invokeAction('install_addon', { file_path: filePath });
      },
      uninstallAddon: async (addonId: string, createBackup: boolean) => {
        return await invokeAction<boolean>('uninstall_addon', { addon_id: addonId, create_backup: createBackup });
      },
      activateAddon: async (addonId: string) => {
        return await invokeAction<AddonInfo>('activate_addon', { addon_id: addonId });
      },
      deactivateAddon: async (addonId: string) => {
        return await invokeAction<AddonInfo>('deactivate_addon', { addon_id: addonId });
      },
      analyzeAddon: async (filePath: string) => {
        return await invokeAction('analyze_addon', { file_path: filePath });
      },
      importAddonFiles: async (filePaths: string[]) => {
        return await invokeAction<any[]>('import_addon_files', { file_paths: filePaths });
      },
      checkDependencies: async (addonId: string) => {
        return await invokeAction('check_dependencies', { addon_id: addonId });
      },
      scanAddonsDirectory: async () => {
        return await invokeAction<AddonInfo[]>('scan_addons_directory');
      },
      installedAddons: [] as InstalledAddon[],
      setInstalledAddons: (installedAddons: InstalledAddon[]) => set({ installedAddons }),
      listInstalledAddons: async () => {
        const list = await invokeAction<InstalledAddon[]>('list_installed_addons');
        set({ installedAddons: list });
        return list;
      },
      setAddonActive: async (uuid: string, addonType: string, active: boolean, worldName?: string) => {
        return await invokeAction<boolean>('set_addon_active_cmd', {
          uuid,
          addon_type: addonType,
          active,
          world_name: worldName ?? null,
        });
      },
      listAddonTrash: async () => {
        return await invokeAction<TrashEntry[]>('list_addon_trash_cmd');
      },
      restoreAddonTrash: async (trashPath: string) => {
        return await invokeAction<boolean>('restore_addon_trash_cmd', { trash_path: trashPath });
      },
      
      // CurseForge
      curseforgeCategories: [] as CurseForgeCategory[],
      setCurseforgeCategories: (categories: CurseForgeCategory[]) => set({ curseforgeCategories: categories }),
      curseforgeSearchMods: async (query?: string, categoryId?: number, gameVersion?: string, pageSize?: number, index?: number) => {
        return await invokeAction<CurseForgeSearchResult>('curseforge_search_mods', {
          query,
          category_id: categoryId,
          game_version: gameVersion,
          page_size: pageSize,
          index,
        });
      },
      curseforgeGetMod: async (modId: number) => {
        return await invokeAction<CurseForgeMod>('curseforge_get_mod', { mod_id: modId });
      },
      curseforgeDownloadMod: async (modId: number, fileId: number) => {
        return await invokeAction('curseforge_download_mod', { mod_id: modId, file_id: fileId });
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
        return await invokeAction<MigratedAddon[]>('preview_addon_migration', { server_path: serverPath });
      },
      
      // Worlds
      worlds: [] as WorldInfo[],
      setWorlds: (worlds: WorldInfo[] | ((prev: WorldInfo[]) => WorldInfo[])) => set((state) => ({ 
        worlds: typeof worlds === 'function' ? worlds(state.worlds) : worlds 
      })),
      activeWorld: null,
      setActiveWorld: (world) => set({ activeWorld: world }),
      createWorldBackup: async (worldId: string) => {
        return await invokeAction('create_world_backup', { world_id: worldId });
      },
      createHoldBackup: async (worldId: string) => {
        return await invokeAction<BackupInfo>('create_hold_backup', { world_id: worldId });
      },
      restoreWorldBackup: async (backupId: string) => {
        return await invokeAction<WorldOperationResult>('restore_world_backup', { backup_id: backupId });
      },
      deleteWorldBackup: async (backupId: string) => {
        return await invokeAction<boolean>('delete_world_backup', { backup_id: backupId });
      },
      getWorldDetails: async (worldId: string) => {
        return await invokeAction('get_world_details', { world_id: worldId });
      },
      openWorldFolder: async (worldId: string) => {
        return await invokeAction<boolean>('open_world_folder', { world_id: worldId });
      },
      scanWorlds: async () => {
        return await invokeAction<WorldInfo[]>('scan_worlds');
      },
      setWorldActive: async (worldId: string, restart?: boolean) => {
        return await invokeAction<WorldOperationResult>('set_world_active', { world_id: worldId, restart: restart ?? true });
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
        return await invokeAction('create_backup', { name, backup_type: backupType, source_path: sourcePath });
      },
      restoreBackup: async (backupId: string, targetPath?: string) => {
        return await invokeAction<WorldOperationResult>('restore_backup', { backup_id: backupId, target_path: targetPath });
      },
      deleteBackup: async (backupId: string) => {
        return await invokeAction<boolean>('delete_backup', { backup_id: backupId });
      },
      getBackupDetails: async (backupId: string) => {
        return await invokeAction('get_backup_details', { backup_id: backupId });
      },
      verifyBackup: async (backupId: string) => {
        return await invokeAction<BackupVerificationResult>('verify_backup', { backup_id: backupId });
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
        return await invokeAction<boolean>('kick_player', { player_name: playerName });
      },
      opPlayer: async (playerName: string) => {
        return await invokeAction<boolean>('op_player', { player_name: playerName });
      },
      deopPlayer: async (playerName: string) => {
        return await invokeAction<boolean>('deop_player', { player_name: playerName });
      },
      allowlistAdd: async (playerName: string) => {
        return await invokeAction<boolean>('allowlist_add', { player_name: playerName });
      },
      allowlistRemove: async (playerName: string) => {
        return await invokeAction<boolean>('allowlist_remove', { player_name: playerName });
      },
      allowlistList: async () => {
        return await invokeAction<string[]>('allowlist_list');
      },
      allowlistReload: async () => {
        return await invokeAction<boolean>('allowlist_reload');
      },
      blocklistAdd: async (playerName: string) => {
        return await invokeAction<boolean>('blocklist_add', { player_name: playerName });
      },
      blocklistRemove: async (playerName: string) => {
        return await invokeAction<boolean>('blocklist_remove', { player_name: playerName });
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
        return await invokeAction<string | null>('select_file', { filter_name: filterName, filter_extensions: filterExtensions, title });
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