export interface ServerConfig {
  server_path: string;
  server_executable: string;
  playit_path: string;
  auto_start_playit: boolean;
  auto_start_server: boolean;
  readonly_mode: boolean;
}

export interface PlayitConfig {
  executable_path: string;
  is_authenticated: boolean;
  tunnel_id?: string;
  tunnel_port?: number;
  tunnel_protocol?: string;
  last_known_status?: string;
}

export interface SystemInfo {
  os: string;
  arch: string;
  local_app_data: string;
  app_data: string;
}

export interface AddonInfo {
  id: string;
  name: string;
  version: string;
  uuid: string;
  addon_type: 'behavior_pack' | 'resource_pack' | 'both' | 'unknown';
  file_path: string;
  original_path?: string;
  is_active: boolean;
  dependencies: string[];
  min_engine_version?: string;
  source?: string;
  manifest_json: any;
  created_at: string;
  updated_at: string;
}

export interface InstalledAddon {
  uuid: string;
  name: string;
  version: string;
  addon_type: 'behavior_pack' | 'resource_pack' | 'both' | 'unknown';
  folder_path: string;
  folder_name: string;
  icon_path?: string;
  active_worlds: string[];
  active_in_current: boolean;
  installed: boolean;
  broken: boolean;
  problem?: string;
  duplicate_uuid: boolean;
  dependencies: string[];
  min_engine_version?: string;
  has_scripts: boolean;
  warnings: string[];
  /** Official/base pack or manually moved to the "Internos" tab. */
  internal: boolean;
}

export interface TrashEntry {
  path: string;
  name: string;
  uuid: string;
  original_path: string;
  deleted_at: string;
}

export interface ActivePack {
  uuid: string;
  name: string;
  version: unknown;
  folder_name: string;
  internal: boolean;
  position: number;
}

export interface ActivePacksInfo {
  world: string;
  behavior: ActivePack[];
  resource: ActivePack[];
}

export interface PackOrderResult {
  world: string;
  behavior: ActivePack[];
  resource: ActivePack[];
  backup_path: string;
  restart_required: boolean;
}

export interface AddonManifest {
  header: ManifestHeader;
  modules: ManifestModule[];
  dependencies: ManifestDependency[];
}

export interface ManifestHeader {
  name: string;
  description?: string;
  uuid: string;
  version: number[];
  min_engine_version?: number[];
}

export interface ManifestModule {
  type: string;
  uuid: string;
  version: number[];
  description?: string;
}

export interface ManifestDependency {
  uuid: string;
  version: number[];
  module_name?: string;
}

export interface WorldInfo {
  id: string;
  name: string;
  path: string;
  is_active: boolean;
  game_mode?: string;
  difficulty?: string;
  level_type?: string;
  seed?: string;
  version?: string;
  size_bytes: number;
  created_at: string;
  updated_at: string;
}

export interface BackupInfo {
  id: string;
  name: string;
  backup_type: 'world' | 'addons' | 'full' | 'config';
  source_path: string;
  backup_path: string;
  size_bytes: number;
  status: 'completed' | 'in_progress' | 'failed' | 'incomplete';
  metadata: any;
  created_at: string;
}

export interface BackupVerificationResult {
  exists: boolean;
  backup_path: string;
  size_bytes: number;
  uncompressed_size_bytes: number;
  file_count: number;
  archive_sha256: string;
  is_complete: boolean;
  errors: string[];
}

export interface PropertyDiff {
  key: string;
  current: string | null;
  proposed: string;
}

export interface PropertiesVersion {
  id: string;
  created_at: string;
  reason: string;
  backup_path: string;
  content: string;
}

export interface PropertyChangeResult {
  backup_path: string;
  changed_keys: string[];
}

export interface WorldOperationResult {
  success: boolean;
  world_name: string;
  world_path: string;
  replaced: boolean;
  was_running: boolean;
  backup_path?: string;
  warnings: string[];
}

export interface McworldInspection {
  valid: boolean;
  suggested_name: string;
  exists: boolean;
  level_dat: boolean;
  file_count: number;
  error?: string;
}

export interface ConsoleLog {
  id: number;
  timestamp: string;
  level: 'info' | 'warn' | 'error' | 'debug' | 'command' | 'output';
  source: 'server' | 'playit' | 'system';
  message: string;
  raw_line?: string;
}

export interface ServerStatus {
  is_running: boolean;
  pid?: number;
  uptime?: string;
  memory_usage?: number;
  cpu_usage?: number;
  players_online: number;
  max_players: number;
  current_world?: string;
  version?: string;
  server_state: string;
  exit_code?: number;
  last_error?: string;
  server_started: boolean;
  process_alive: boolean;
  port_responding: boolean;
  port?: number;
  transport?: string;
  error_hint?: string;
  last_lines: string[];
}

export interface PerformanceSettings {
  view_distance: string;
  tick_distance: string;
  max_threads: string;
}

export interface PerformanceMetrics {
  pid: number | null;
  cpu_usage_percent: number | null;
  memory_bytes: number | null;
}

export interface PerformanceSettingsSaveResult {
  settings: PerformanceSettings;
  backup_path: string;
}

export interface PlayitStatus {
  is_running: boolean;
  pid?: number;
  is_authenticated: boolean;
  tunnel_info?: TunnelInfo;
  uptime?: string;
  tunnel_state: string;
  claim_link?: string;
  last_lines: string[];
  executable_detected: boolean;
  process_started: boolean;
  agent_linked: boolean;
  tunnel_connected: boolean;
  agent_id?: string;
  tunnel_count: number;
  public_address?: string;
}

export interface TunnelInfo {
  tunnel_id: string;
  port: number;
  protocol: string;
  address: string;
  is_active: boolean;
}

export interface PlayerInfo {
  name: string;
  uuid?: string;
  xuid?: string;
  platform?: string;
  connected_at: string;
  ping?: number;
}

export interface AppConfig {
  server: ServerConfig;
  playit: PlayitConfig;
  theme: string;
  language: string;
  auto_refresh_interval: number;
  show_demo_data: boolean;
}

export interface ImportResult {
  success: boolean;
  addon?: AddonInfo;
  error?: string;
  warnings: string[];
}

export interface DependencyCheckResult {
  has_missing: boolean;
  missing_dependencies: string[];
  has_conflicts: boolean;
  conflicting_addons: string[];
}

export interface ServerDetectionResult {
  path: string;
  has_executable: boolean;
  executable_name: string;
  server_properties_exists: boolean;
  behavior_packs_exists: boolean;
  resource_packs_exists: boolean;
  worlds_exists: boolean;
  playit_exists: boolean;
  version?: string;
  level_name?: string;
  max_players?: string;
  port?: string;
  gamemode?: string;
  difficulty?: string;
}

export interface PlayitDetectionResult {
  found: boolean;
  path: string;
  is_authenticated: boolean;
  config_exists: boolean;
}

export interface MigratedAddon {
  name: string;
  addon_type: string;
  version: string;
  uuid: string;
  dependencies: string[];
  original_path: string;
  is_active: boolean;
  source?: string;
}

export interface MigrationResult {
  success: boolean;
  addons_found: MigratedAddon[];
  backup_path: string;
  report_path: string;
  error?: string;
  warnings: string[];
}

export interface BackupVerificationResult {
  exists: boolean;
  size_bytes: number;
  file_count: number;
  is_complete: boolean;
  errors: string[];
}

export interface ConsoleStats {
  total_logs: number;
  error_count: number;
  warning_count: number;
  command_count: number;
  server_logs: number;
  playit_logs: number;
  system_logs: number;
}

// CurseForge types
export interface CurseForgeCategory {
  id: number;
  game_id: number;
  name: string;
  slug: string;
  url: string;
  icon_url?: string;
  date_modified: string;
  is_class: boolean;
  class_id?: number;
  parent_category_id?: number;
}

export interface CurseForgeModLinks {
  website_url?: string;
  wiki_url?: string;
  issues_url?: string;
  source_url?: string;
}

export interface CurseForgeAuthor {
  id: number;
  name: string;
  url: string;
}

export interface CurseForgeGameVersion {
  game_version_name: string;
  game_version_type_id: number;
  game_version: string;
  version: string;
}

export interface CurseForgeFileDependency {
  mod_id: number;
  relation_type: number;
}

export interface CurseForgeFileModule {
  fingerprint: number;
  folder_name: string;
}

export interface CurseForgeFile {
  id: number;
  game_id: number;
  mod_id: number;
  is_available: boolean;
  display_name: string;
  file_name: string;
  release_type: number;
  file_status: number;
  hash?: string;
  file_date: string;
  file_length: number;
  download_url: string;
  game_versions: string[];
  sortable_game_versions: CurseForgeGameVersion[];
  dependencies: CurseForgeFileDependency[];
  alternate_file_id?: number;
  is_server_pack: boolean;
  file_fingerprint: number;
  modules: CurseForgeFileModule[];
}

export interface CurseForgeMod {
  id: number;
  game_id: number;
  name: string;
  slug: string;
  links: CurseForgeModLinks;
  summary: string;
  status: number;
  download_count: number;
  is_featured: boolean;
  primary_category_id: number;
  categories: CurseForgeCategory[];
  authors: CurseForgeAuthor[];
  latest_files: CurseForgeFile[];
  date_created: string;
  date_modified: string;
  date_released: string;
  allow_mod_distribution: boolean;
  game_popularity_rank: number;
  is_available: boolean;
  thumbs_up_count: number;
}

export interface CurseForgeSearchResult {
  data: CurseForgeMod[];
  pagination: CurseForgePagination;
}

export interface CurseForgePagination {
  index: number;
  page_size: number;
  result_count: number;
  total_count: number;
}

// Pack Test Environment types
export interface PackTestConfig {
  world_name: string;
  addon_ids: string[];
  game_mode: string;
  difficulty: string;
  max_players: number;
}

export interface PackTestResult {
  success: boolean;
  test_dir: string;
  server_path: string;
  error?: string;
  instructions: string[];
}

// Migration types
export interface MigrationConfig {
  server_path: string;
  selected_addon_uuids: string[];
}

export interface MigrationResult {
  success: boolean;
  addons_found: MigratedAddon[];
  backup_path: string;
  report_path: string;
  error?: string;
  warnings: string[];
}

export interface MigratedAddon {
  name: string;
  addon_type: string;
  version: string;
  uuid: string;
  dependencies: string[];
  original_path: string;
  is_active: boolean;
  source?: string;
}