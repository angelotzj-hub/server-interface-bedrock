import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useAppStore } from '../store';
import {
  FolderOpen, Save, Server, HardDrive, Database,
  Key, RefreshCw, CheckCircle, AlertCircle,
  Info, ExternalLink, Download, Palette,
  Shield, RotateCcw, FileText, File, Play, X
} from 'lucide-react';

export function SettingsPage() {
  const {
    config,
    updateConfig,
    selectServerDirectory,
    selectServerExecutable,
    selectServerProperties,
    selectPlayitExecutable,
    updateServerConfig,
  } = useAppStore();
  const [serverPath, setServerPath] = useState(config?.server?.server_path || '');
  const [serverExecutable, setServerExecutable] = useState(config?.server?.server_executable || 'bedrock_server.exe');
  const [serverProperties, setServerProperties] = useState('');
  const [playitPath, setPlayitPath] = useState(config?.playit?.executable_path || '');
  const [autoStartPlayit, setAutoStartPlayit] = useState(config?.server?.auto_start_playit ?? true);
  const [autoStartServer, setAutoStartServer] = useState(config?.server?.auto_start_server ?? false);
  const [readonlyMode, setReadonlyMode] = useState(config?.server?.readonly_mode ?? false);
  const [theme, setTheme] = useState(config?.theme || 'dark');
  const [language, setLanguage] = useState(config?.language || 'es');
  const [autoRefresh, setAutoRefresh] = useState(config?.auto_refresh_interval || 5000);
  const [showDemoData, setShowDemoData] = useState(config?.show_demo_data ?? true);
  const [consoleFontSize, setConsoleFontSize] = useState(() => {
    const saved = Number(localStorage.getItem('console-font-size'));
    return Number.isFinite(saved) && saved >= 10 && saved <= 20 ? saved : 13;
  });
  const [detecting, setDetecting] = useState(false);
  const [detectionResult, setDetectionResult] = useState<any>(null);
  const [saving, setSaving] = useState(false);
  const [addonsDir, setAddonsDir] = useState('');
  const [migrationDir, setMigrationDir] = useState('');

  useEffect(() => {
    document.documentElement.style.setProperty('--console-font-size', `${consoleFontSize}px`);
    localStorage.setItem('console-font-size', String(consoleFontSize));
  }, [consoleFontSize]);
  const [desktopPath, setDesktopPath] = useState('');
  // Validation states
  const [serverPathValid, setServerPathValid] = useState<boolean | null>(null);
  const [serverExecutableValid, setServerExecutableValid] = useState<boolean | null>(null);
  const [serverPropertiesValid, setServerPropertiesValid] = useState<boolean | null>(null);
  const [playitPathValid, setPlayitPathValid] = useState<boolean | null>(null);

  const handleSelectServerDir = async () => {
    try {
      setDetecting(true);
      const path = await selectServerDirectory();
      if (path) {
        setServerPath(path);
        setServerPathValid(true);
        // Auto-detect playit
        const result = await detectPlayitInPath(path);
        if (result.found) {
          setPlayitPath(result.path);
          setPlayitPathValid(true);
        }
        setDetectionResult(result);
      }
    } catch (error) {
      console.error('Failed to select directory:', error);
    } finally {
      setDetecting(false);
    }
  };

  const handleSelectServerExecutable = async () => {
    try {
      const path = await selectServerExecutable();
      if (path) {
        setServerExecutable(path);
        setServerExecutableValid(true);
      }
    } catch (error) {
      console.error('Failed to select server executable:', error);
    }
  };

  const handleSelectServerProperties = async () => {
    try {
      const path = await selectServerProperties();
      if (path) {
        setServerProperties(path);
        setServerPropertiesValid(true);
      }
    } catch (error) {
      console.error('Failed to select server.properties:', error);
    }
  };

  const handleSelectPlayitExecutable = async () => {
    try {
      const path = await selectPlayitExecutable();
      if (path) {
        setPlayitPath(path);
        setPlayitPathValid(true);
      }
    } catch (error) {
      console.error('Failed to select Playit executable:', error);
    }
  };

  const clearPath = (type: 'server' | 'executable' | 'properties' | 'playit') => {
    switch (type) {
      case 'server': setServerPath(''); setServerPathValid(null); break;
      case 'executable': setServerExecutable(''); setServerExecutableValid(null); break;
      case 'properties': setServerProperties(''); setServerPropertiesValid(null); break;
      case 'playit': setPlayitPath(''); setPlayitPathValid(null); break;
    }
  };

  const detectPlayitInPath = async (serverPath: string): Promise<{ found: boolean; path: string; is_authenticated: boolean; config_exists: boolean }> => {
    try {
      return await invoke('detect_playit', { serverPath });
    } catch (error) {
      return { found: false, path: '', is_authenticated: false, config_exists: false };
    }
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      await updateServerConfig({
        server_path: serverPath,
        server_executable: serverExecutable,
        playit_path: playitPath,
        auto_start_playit: autoStartPlayit,
        auto_start_server: autoStartServer,
        readonly_mode: readonlyMode,
      });

      updateConfig('theme', theme);
      updateConfig('language', language);
      updateConfig('auto_refresh_interval', autoRefresh);
      updateConfig('show_demo_data', showDemoData);

      // Update playit config
      await invoke('update_playit_config_cmd', { executablePath: playitPath });

      alert('Configuración guardada correctamente');
    } catch (error) {
      console.error('Failed to save config:', error);
      alert('Error al guardar la configuración');
    } finally {
      setSaving(false);
    }
  };

  const loadPaths = async () => {
    try {
      const [addons, migration, desktop] = await Promise.all([
        invoke<string>('get_addons_directory'),
        invoke<string>('get_migration_backup_dir'),
        invoke<string>('get_desktop_path'),
      ]);
      setAddonsDir(addons);
      setMigrationDir(migration);
      setDesktopPath(desktop);
    } catch (error) {
      console.error('Failed to load paths:', error);
    }
  };

  const getValidationIcon = (valid: boolean | null) => {
    if (valid === null) return <Info size={16} style={{ color: 'var(--text-muted)' }} />;
    return valid ? (
      <CheckCircle size={16} style={{ color: 'var(--status-running)' }} />
    ) : (
      <AlertCircle size={16} style={{ color: 'var(--status-stopped)' }} />
    );
  };

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '24px', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: '700', marginBottom: '4px' }}>Configuración</h2>
          <p style={{ color: 'var(--text-secondary)' }}>Configura la aplicación y conecta tu servidor Bedrock real</p>
        </div>

        <button className="btn btn-primary" onClick={handleSave} disabled={saving}>
          <Save size={18} className={saving ? 'animate-spin' : ''} />
          <span>{saving ? 'Guardando...' : 'Guardar Cambios'}</span>
        </button>
      </div>

      {/* Server Connection Section */}
      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-header">
          <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
            <div className="stat-icon cyan"><Server size={24} /></div>
            <h2 className="card-title">Conectar Servidor Bedrock</h2>
          </div>
        </div>
        <div className="card-content">
          <div style={{ marginBottom: '24px', padding: '16px', background: readonlyMode ? 'rgba(16, 185, 129, 0.1)' : 'rgba(245, 158, 11, 0.1)', borderRadius: '8px', border: `1px solid ${readonlyMode ? 'rgba(16, 185, 129, 0.2)' : 'rgba(245, 158, 11, 0.2)'}` }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
              <div className={`stat-icon ${readonlyMode ? 'green' : 'orange'}`}>
                {readonlyMode ? <CheckCircle size={20} /> : <AlertCircle size={20} />}
              </div>
              <div>
                <h4 style={{ marginBottom: '4px' }}>
                  {readonlyMode ? 'Modo Solo Lectura Activo' : 'Modo Edición Activo'}
                </h4>
                <p style={{ color: 'var(--text-secondary)', fontSize: '0.875rem' }}>
                  {readonlyMode
                    ? 'La aplicación solo leerá la configuración del servidor sin modificar archivos. Las operaciones de instalación, activación y migración requieren confirmación explícita.'
                    : 'La aplicación puede modificar archivos del servidor. Usa con precaución.'}
                </p>
              </div>
              <label style={{ display: 'flex', alignItems: 'center', gap: '8px', marginLeft: 'auto', cursor: 'pointer' }}>
                <input
                  type="checkbox"
                  checked={readonlyMode}
                  onChange={(e) => setReadonlyMode(e.target.checked)}
                  style={{ accentColor: 'var(--color-accent-purple)' }}
                />
                <span style={{ fontSize: '0.875rem', fontWeight: 500 }}>{readonlyMode ? 'Solo Lectura' : 'Edición'}</span>
              </label>
            </div>
          </div>

          {/* Server Folder (Directory Picker) */}
          <div className="form-group">
            <label className="form-label">Carpeta del Servidor Bedrock</label>
            <div style={{ display: 'flex', gap: '8px' }}>
              <input
                type="text"
                className={`form-input ${serverPathValid === false ? 'border-danger' : ''}`}
                value={serverPath}
                onChange={(e) => setServerPath(e.target.value)}
                placeholder="C:\\ruta\\a\\tu\\servidor\\bedrock"
                style={{ flex: 1 }}
                readOnly
              />
              <button className="btn btn-secondary" onClick={handleSelectServerDir} disabled={detecting}>
                <FolderOpen size={18} className={detecting ? 'animate-spin' : ''} />
                <span>Carpeta</span>
              </button>
              <button className="btn btn-outline" onClick={() => clearPath('server')} disabled={!serverPath}>
                <X size={16} />
                <span>Limpiar</span>
              </button>
              {serverPathValid !== null && (
                <span style={{ fontSize: '0.75rem', marginLeft: '8px' }}>
                  {getValidationIcon(serverPathValid)}
                  {serverPathValid ? 'Válido' : 'Inválido'}
                </span>
              )}
            </div>
            <p style={{ fontSize: '0.75rem', color: 'var(--text-muted)', marginTop: '8px' }}>
              Selecciona la carpeta raíz donde está bedrock_server.exe. La aplicación detectará automáticamente la estructura.
            </p>
          </div>

          {/* Server Executable (File Picker) */}
          <div className="form-group">
            <label className="form-label">Ejecutable del Servidor</label>
            <div style={{ display: 'flex', gap: '8px' }}>
              <input
                type="text"
                className={`form-input ${serverExecutableValid === false ? 'border-danger' : ''}`}
                value={serverExecutable}
                onChange={(e) => setServerExecutable(e.target.value)}
                placeholder="C:\\ruta\\a\\bedrock_server.exe"
                style={{ flex: 1 }}
                readOnly
              />
              <button className="btn btn-secondary" onClick={handleSelectServerExecutable} disabled={detecting}>
                <File size={18} />
                <span>Archivo</span>
              </button>
              <button className="btn btn-outline" onClick={() => clearPath('executable')} disabled={!serverExecutable}>
                <X size={16} />
                <span>Limpiar</span>
              </button>
              {serverExecutableValid !== null && (
                <span style={{ fontSize: '0.75rem', marginLeft: '8px' }}>
                  {getValidationIcon(serverExecutableValid)}
                  {serverExecutableValid ? 'Válido' : 'Inválido'}
                </span>
              )}
            </div>
            <p style={{ fontSize: '0.75rem', color: 'var(--text-muted)', marginTop: '8px' }}>
              Selecciona el ejecutable bedrock_server.exe. Debe ser un archivo .exe existente.
            </p>
          </div>

          {/* Server Properties (File Picker) */}
          <div className="form-group">
            <label className="form-label">Archivo de Configuración</label>
            <div style={{ display: 'flex', gap: '8px' }}>
              <input
                type="text"
                className={`form-input ${serverPropertiesValid === false ? 'border-danger' : ''}`}
                value={serverProperties}
                onChange={(e) => setServerProperties(e.target.value)}
                placeholder="C:\\ruta\\a\\server.properties"
                style={{ flex: 1 }}
                readOnly
              />
              <button className="btn btn-secondary" onClick={handleSelectServerProperties} disabled={detecting}>
                <FileText size={18} />
                <span>Archivo</span>
              </button>
              <button className="btn btn-outline" onClick={() => clearPath('properties')} disabled={!serverProperties}>
                <X size={16} />
                <span>Limpiar</span>
              </button>
              {serverPropertiesValid !== null && (
                <span style={{ fontSize: '0.75rem', marginLeft: '8px' }}>
                  {getValidationIcon(serverPropertiesValid)}
                  {serverPropertiesValid ? 'Válido' : 'Inválido'}
                </span>
              )}
            </div>
            <p style={{ fontSize: '0.75rem', color: 'var(--text-muted)', marginTop: '8px' }}>
              Selecciona el archivo server.properties del servidor.
            </p>
          </div>

          {/* Detection Result */}
          {detectionResult && (
            <div style={{ marginTop: '16px', padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <h4 style={{ marginBottom: '12px', display: 'flex', alignItems: 'center', gap: '8px' }}>
                <Info size={18} />
                Resultado de Detección
              </h4>
              <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(200px, 1fr))', gap: '12px', fontSize: '0.875rem' }}>
                <div>
                  <span style={{ color: 'var(--text-muted)' }}>Ejecutable: </span>
                  <span className={detectionResult.has_executable ? 'text-success' : 'text-error'}>
                    {detectionResult.has_executable ? '✓ Encontrado' : '✗ No encontrado'}
                  </span>
                </div>
                <div>
                  <span style={{ color: 'var(--text-muted)' }}>server.properties: </span>
                  <span className={detectionResult.server_properties_exists ? 'text-success' : 'text-error'}>
                    {detectionResult.server_properties_exists ? '✓ Existe' : '✗ No encontrado'}
                  </span>
                </div>
                <div>
                  <span style={{ color: 'var(--text-muted)' }}>behavior_packs: </span>
                  <span className={detectionResult.behavior_packs_exists ? 'text-success' : 'text-error'}>
                    {detectionResult.behavior_packs_exists ? '✓ Existe' : '✗ No encontrado'}
                  </span>
                </div>
                <div>
                  <span style={{ color: 'var(--text-muted)' }}>resource_packs: </span>
                  <span className={detectionResult.resource_packs_exists ? 'text-success' : 'text-error'}>
                    {detectionResult.resource_packs_exists ? '✓ Existe' : '✗ No encontrado'}
                  </span>
                </div>
                <div>
                  <span style={{ color: 'var(--text-muted)' }}>worlds: </span>
                  <span className={detectionResult.worlds_exists ? 'text-success' : 'text-error'}>
                    {detectionResult.worlds_exists ? '✓ Existe' : '✗ No encontrado'}
                  </span>
                </div>
                <div>
                  <span style={{ color: 'var(--text-muted)' }}>Playit: </span>
                  <span className={detectionResult.playit_exists ? 'text-success' : 'text-error'}>
                    {detectionResult.playit_exists ? '✓ Encontrado' : '✗ No encontrado'}
                  </span>
                </div>
                {detectionResult.version && (
                  <div style={{ gridColumn: '1 / -1' }}>
                    <span style={{ color: 'var(--text-muted)' }}>Versión del servidor: </span>
                    <strong>{detectionResult.version}</strong>
                  </div>
                )}
                {detectionResult.level_name && (
                  <div style={{ gridColumn: '1 / -1' }}>
                    <span style={{ color: 'var(--text-muted)' }}>Mundo activo: </span>
                    <strong>{detectionResult.level_name}</strong>
                  </div>
                )}
              </div>
            </div>
          )}

          <div style={{ marginTop: '24px', paddingTop: '24px', borderTop: '1px solid var(--glass-border)' }}>
            <h4 style={{ marginBottom: '16px', display: 'flex', alignItems: 'center', gap: '8px' }}>
              <Key size={18} />
              Configuración de Playit
            </h4>
            <div className="form-group">
              <label className="form-label">Ruta de playit.exe</label>
              <div style={{ display: 'flex', gap: '8px' }}>
                <input
                  type="text"
                  className={`form-input ${playitPathValid === false ? 'border-danger' : ''}`}
                  value={playitPath}
                  onChange={(e) => setPlayitPath(e.target.value)}
                  placeholder="C:\\ruta\\al\\playit-windows-x86_64-signed.exe"
                  style={{ flex: 1 }}
                  readOnly
                />
                <button className="btn btn-secondary" onClick={handleSelectPlayitExecutable} disabled={detecting}>
                  <Play size={18} />
                  <span>Archivo</span>
                </button>
                <button className="btn btn-outline" onClick={() => clearPath('playit')} disabled={!playitPath}>
                  <X size={16} />
                  <span>Limpiar</span>
                </button>
                {playitPathValid !== null && (
                  <span style={{ fontSize: '0.75rem', marginLeft: '8px' }}>
                    {getValidationIcon(playitPathValid)}
                    {playitPathValid ? 'Válido' : 'Inválido'}
                  </span>
                )}
              </div>
              <p style={{ fontSize: '0.75rem', color: 'var(--text-muted)', marginTop: '8px' }}>
                Selecciona el ejecutable de Playit (ej: playit-windows-x86_64-signed.exe).
              </p>
            </div>
          </div>
        </div>
      </div>

      {/* Startup Options */}
      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-header">
          <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
            <div className="stat-icon purple"><Database size={24} /></div>
            <h2 className="card-title">Opciones de Inicio</h2>
          </div>
        </div>
        <div className="card-content">
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(300px, 1fr))', gap: '16px' }}>
            <label className="form-checkbox" style={{ padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <input
                type="checkbox"
                checked={autoStartPlayit}
                onChange={(e) => setAutoStartPlayit(e.target.checked)}
                style={{ accentColor: 'var(--color-accent-purple)' }}
              />
              <div>
                <div style={{ fontWeight: 500 }}>Iniciar Playit automáticamente</div>
                <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>
                  Inicia Playit automáticamente al iniciar el servidor
                </div>
              </div>
            </label>
            <label className="form-checkbox" style={{ padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <input
                type="checkbox"
                checked={autoStartServer}
                onChange={(e) => setAutoStartServer(e.target.checked)}
                style={{ accentColor: 'var(--color-accent-purple)' }}
              />
              <div>
                <div style={{ fontWeight: 500 }}>Iniciar servidor automáticamente</div>
                <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>
                  Inicia el servidor Bedrock al abrir la aplicación
                </div>
              </div>
            </label>
          </div>
        </div>
      </div>

      {/* Appearance */}
      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-header">
          <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
            <div className="stat-icon orange"><Palette size={24} /></div>
            <h2 className="card-title">Apariencia</h2>
          </div>
        </div>
        <div className="card-content">
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(250px, 1fr))', gap: '16px' }}>
            <div>
              <label className="form-label">Tema</label>
              <select value={theme} onChange={(e) => setTheme(e.target.value)} className="form-select">
                <option value="dark">Oscuro (Night Blue)</option>
                <option value="light">Claro</option>
                <option value="system">Sistema</option>
              </select>
            </div>
            <div>
              <label className="form-label">Tamaño de fuente de la consola: {consoleFontSize}px</label>
              <input
                type="range"
                min="10"
                max="20"
                step="1"
                value={consoleFontSize}
                onChange={(event) => setConsoleFontSize(Number(event.target.value))}
                aria-label="Tamaño de fuente de la consola"
                style={{ width: '100%' }}
              />
            </div>
            <div>
              <label className="form-label">Idioma</label>
              <select value={language} onChange={(e) => setLanguage(e.target.value)} className="form-select">
                <option value="es">Español</option>
                <option value="en">English</option>
              </select>
            </div>
          </div>
        </div>
      </div>

      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-header">
          <h2 className="card-title">Atajos de teclado</h2>
        </div>
        <div className="card-content">
          <ul style={{ color: 'var(--text-secondary)', lineHeight: 1.9, paddingLeft: 20 }}>
            <li><kbd>Ctrl+K</kbd>: abrir o cerrar la paleta de comandos.</li>
            <li><kbd>Ctrl+1</kbd>–<kbd>Ctrl+9</kbd>: ir a una de las primeras nueve pestañas; las demás están disponibles desde la paleta.</li>
            <li><kbd>Esc</kbd>: cerrar diálogos y la paleta.</li>
            <li>En Consola, <kbd>↑</kbd>/<kbd>↓</kbd>: recorrer el historial de comandos.</li>
          </ul>
        </div>
      </div>

      {/* Advanced */}
      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-header">
          <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
            <div className="stat-icon cyan"><Shield size={24} /></div>
            <h2 className="card-title">Avanzado</h2>
          </div>
        </div>
        <div className="card-content">
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(250px, 1fr))', gap: '16px' }}>
            <div>
              <label className="form-label">Intervalo de actualización (ms)</label>
              <input
                type="number"
                className="form-input"
                value={autoRefresh}
                onChange={(e) => setAutoRefresh(parseInt(e.target.value) || 5000)}
                min="1000"
                max="60000"
                step="1000"
              />
            </div>
            <label className="form-checkbox" style={{ display: 'flex', alignItems: 'center', padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <input
                type="checkbox"
                checked={showDemoData}
                onChange={(e) => setShowDemoData(e.target.checked)}
                style={{ accentColor: 'var(--color-accent-purple)' }}
              />
              <div>
                <div style={{ fontWeight: 500 }}>Mostrar datos DEMO</div>
                <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>
                  Muestra datos simulados cuando el servidor no está conectado
                </div>
              </div>
            </label>
          </div>
        </div>
      </div>

      {/* Paths Info */}
      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-header">
          <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
            <div className="stat-icon green"><FolderOpen size={24} /></div>
            <h2 className="card-title">Rutas de la Aplicación</h2>
          </div>
        </div>
        <div className="card-content">
          <button className="btn btn-secondary" onClick={loadPaths} style={{ marginBottom: '16px' }}>
            <RefreshCw size={18} />
            <span>Actualizar Rutas</span>
          </button>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(300px, 1fr))', gap: '16px' }}>
            <div style={{ padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '8px', marginBottom: '8px' }}>
                <Database size={18} style={{ color: 'var(--color-accent-cyan)' }} />
                <strong>Directorio de Addons</strong>
              </div>
              <code style={{ fontSize: '0.75rem', color: 'var(--text-secondary)', wordBreak: 'break-all', display: 'block' }}>
                {addonsDir || 'Cargando...'}
              </code>
            </div>
            <div style={{ padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '8px', marginBottom: '8px' }}>
                <HardDrive size={18} style={{ color: 'var(--color-accent-purple)' }} />
                <strong>Directorio de Backups de Migración</strong>
              </div>
              <code style={{ fontSize: '0.75rem', color: 'var(--text-secondary)', wordBreak: 'break-all', display: 'block' }}>
                {migrationDir || 'Cargando...'}
              </code>
            </div>
            <div style={{ padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '8px', marginBottom: '8px' }}>
                <Download size={18} style={{ color: 'var(--status-warning)' }} />
                <strong>Escritorio (para reportes)</strong>
              </div>
              <code style={{ fontSize: '0.75rem', color: 'var(--text-secondary)', wordBreak: 'break-all', display: 'block' }}>
                {desktopPath || 'Cargando...'}
              </code>
            </div>
          </div>
        </div>
      </div>

      {/* Migration Section */}
      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-header">
          <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
            <div className="stat-icon orange"><RefreshCw size={24} /></div>
            <h2 className="card-title">Migración de Addons Anteriores</h2>
          </div>
        </div>
        <div className="card-content">
          <div style={{ padding: '20px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
            <h4 style={{ marginBottom: '12px', display: 'flex', alignItems: 'center', gap: '8px' }}>
              <Info size={18} style={{ color: 'var(--color-accent-cyan)' }} />
              ¿Qué hace la migración?
            </h4>
            <ul style={{ color: 'var(--text-secondary)', fontSize: '0.875rem', lineHeight: 1.8, paddingLeft: '20px' }}>
              <li>Escanea <code>behavior_packs</code>, <code>resource_packs</code> y carpetas <code>_BP</code>/<code>_RP</code></li>
              <li>Analiza <code>manifest.json</code> para extraer nombre, UUID, versión, dependencias</li>
              <li>Genera reporte <code>SERVER_BEDROCK_INTERFACE_ADDONS_ANTERIORES.txt</code> en el Escritorio</li>
              <li>Crea backup en <code>%LOCALAPPDATA%\\SERVER BEDROCK INTERFACE\\Backups\\</code></li>
              <li>Permite revisar y seleccionar qué addons retirar</li>
            </ul>
            <div style={{ marginTop: '16px', paddingTop: '16px', borderTop: '1px solid var(--glass-border)' }}>
              <button className="btn btn-primary" disabled>
                <RotateCcw size={18} />
                <span>Ejecutar Migración (Próximamente)</span>
              </button>
            </div>
          </div>
        </div>
      </div>

      {/* About */}
      <div className="card">
        <div className="card-header">
          <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
            <div className="stat-icon purple"><Info size={24} /></div>
            <h2 className="card-title">Acerca de</h2>
          </div>
        </div>
        <div className="card-content">
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(250px, 1fr))', gap: '24px' }}>
            <div>
              <h4 style={{ marginBottom: '12px' }}>SERVER BEDROCK INTERFACE</h4>
              <p style={{ color: 'var(--text-secondary)', fontSize: '0.875rem', lineHeight: 1.6 }}>
                Gestor completo para servidores Minecraft Bedrock Dedicated Server.
                Inspirado en Prism Launcher, diseñado para administración visual y eficiente.
              </p>
              <div style={{ marginTop: '16px', fontSize: '0.875rem', color: 'var(--text-muted)' }}>
                <strong>Versión:</strong> 1.0.0<br />
                <strong>Tecnología:</strong> Tauri 2 + React + TypeScript + Rust<br />
                <strong>Base de datos:</strong> SQLite (rusqlite)
              </div>
            </div>
            <div>
              <h4 style={{ marginBottom: '12px' }}>Enlaces Útiles</h4>
              <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
                <a href="https://www.minecraft.net/en-us/download/server/bedrock" target="_blank" className="btn btn-secondary btn-sm" style={{ justifyContent: 'flex-start' }}>
                  <Download size={16} />
                  <span>Descargar Bedrock Server</span>
                </a>
                <a href="https://playit.gg/download" target="_blank" className="btn btn-secondary btn-sm" style={{ justifyContent: 'flex-start' }}>
                  <ExternalLink size={16} />
                  <span>Descargar Playit.gg</span>
                </a>
                <a href="https://tauri.app" target="_blank" className="btn btn-secondary btn-sm" style={{ justifyContent: 'flex-start' }}>
                  <ExternalLink size={16} />
                  <span>Documentación Tauri</span>
                </a>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
