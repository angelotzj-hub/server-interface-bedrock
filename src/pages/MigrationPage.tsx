import { useState } from 'react';
import { useAppStore } from '../store';
import { 
  FolderOpen, Search, Package, FileJson, RotateCcw, CheckCircle, AlertCircle, 
  Info, X, Database, ArrowRight, Copy
} from 'lucide-react';

export function MigrationPage() {
  const { 
    config,
    runAddonMigration,
    previewAddonMigration,
    selectServerDirectory,
    addNotification
  } = useAppStore();
  
  const [serverPath, setServerPath] = useState(config?.server?.server_path || '');
  const [scanning, setScanning] = useState(false);
  const [previewAddons, setPreviewAddons] = useState<any[]>([]);
  const [selectedUuids, setSelectedUuids] = useState<string[]>([]);
  const [migrating, setMigrating] = useState(false);
  const [migrationResult, setMigrationResult] = useState<any>(null);
  const [showDetails, setShowDetails] = useState(false);

  const handleSelectServerDir = async () => {
    try {
      const path = await selectServerDirectory();
      if (path) {
        setServerPath(path);
      }
    } catch (error) {
      console.error('Failed to select directory:', error);
      addNotification({
        type: 'error',
        title: 'Error',
        message: 'No se pudo seleccionar el directorio',
      });
    }
  };

  const handlePreview = async () => {
    if (!serverPath) {
      addNotification({
        type: 'warning',
        title: 'Sin ruta de servidor',
        message: 'Selecciona la carpeta del servidor primero',
      });
      return;
    }

    setScanning(true);
    try {
      const migrated = await previewAddonMigration(serverPath);
      setPreviewAddons(migrated);
      setSelectedUuids(migrated.map(a => a.uuid));
      
      addNotification({
        type: 'success',
        title: 'Escaneo completado',
        message: `Se encontraron ${migrated.length} addons para migrar`,
      });
    } catch (error) {
      console.error('Failed to preview migration:', error);
      addNotification({
        type: 'error',
        title: 'Error de escaneo',
        message: 'No se pudieron escanear los addons del servidor',
      });
    } finally {
      setScanning(false);
    }
  };

  const handleMigrate = async () => {
    if (!serverPath) {
      addNotification({
        type: 'warning',
        title: 'Sin ruta de servidor',
        message: 'Selecciona la carpeta del servidor primero',
      });
      return;
    }

    if (selectedUuids.length === 0) {
      addNotification({
        type: 'warning',
        title: 'Sin addons seleccionados',
        message: 'Selecciona al menos un addon para migrar',
      });
      return;
    }

    setMigrating(true);
    try {
      const result = await runAddonMigration({
        server_path: serverPath,
        selected_addon_uuids: selectedUuids,
      });
      
      setMigrationResult(result);
      setShowDetails(true);
      
      if (result.success) {
        addNotification({
          type: 'success',
          title: 'Migración completada',
          message: `${result.addons_found.length} addons migrados correctamente`,
        });
      } else {
        addNotification({
          type: 'error',
          title: 'Error en migración',
          message: result.error || 'Error desconocido',
        });
      }
    } catch (error) {
      console.error('Failed to run migration:', error);
      addNotification({
        type: 'error',
        title: 'Error de migración',
        message: 'No se pudo ejecutar la migración',
      });
    } finally {
      setMigrating(false);
    }
  };

  const toggleUuid = (uuid: string) => {
    setSelectedUuids(prev => 
      prev.includes(uuid) 
        ? prev.filter(u => u !== uuid)
        : [...prev, uuid]
    );
  };

  const toggleAll = () => {
    if (selectedUuids.length === previewAddons.length) {
      setSelectedUuids([]);
    } else {
      setSelectedUuids(previewAddons.map(a => a.uuid));
    }
  };

  const copyToClipboard = (text: string) => {
    navigator.clipboard.writeText(text);
    addNotification({
      type: 'success',
      title: 'Copiado',
      message: 'Ruta copiada al portapapeles',
    });
  };

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '24px', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: '700', marginBottom: '4px' }}>Migración de Addons Anteriores</h2>
          <p style={{ color: 'var(--text-secondary)' }}>Detecta y migra addons instalados manualmente en behavior_packs, resource_packs, _BP y _RP</p>
        </div>
      </div>

      {/* Step 1: Server Selection */}
      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-header">
          <h3 className="card-title">Paso 1: Seleccionar Servidor</h3>
        </div>
        <div className="card-content" style={{ padding: '24px' }}>
          <div style={{ display: 'flex', gap: '16px', flexWrap: 'wrap', alignItems: 'flex-end' }}>
            <div style={{ flex: 1, minWidth: '300px' }}>
              <label className="form-label">Carpeta del Servidor Bedrock</label>
              <div style={{ display: 'flex', gap: '8px' }}>
                <input
                  type="text"
                  className="form-input"
                  value={serverPath}
                  onChange={(e) => setServerPath(e.target.value)}
                  placeholder="C:\\ruta\\a\\tu\\servidor\\bedrock"
                  style={{ flex: 1 }}
                  readOnly
                />
                <button className="btn btn-secondary" onClick={handleSelectServerDir}>
                  <FolderOpen size={18} />
                  <span>Examinar</span>
                </button>
              </div>
              <p style={{ fontSize: '0.75rem', color: 'var(--text-muted)', marginTop: '8px' }}>
                Selecciona la carpeta raíz donde está bedrock_server.exe. Se escanearán behavior_packs, resource_packs, _BP y _RP.
              </p>
            </div>
            
            <button 
              className="btn btn-primary"
              onClick={handlePreview}
              disabled={scanning || !serverPath}
              style={{ padding: '12px 24px' }}
            >
              {scanning ? (
                <>
                  <RotateCcw size={18} className="animate-spin" />
                  <span style={{ marginLeft: '8px' }}>Escaneando...</span>
                </>
              ) : (
                <>
                  <Search size={18} />
                  <span style={{ marginLeft: '8px' }}>Escanear Addons</span>
                </>
              )}
            </button>
          </div>
        </div>
      </div>

      {/* Step 2: Preview Addons */}
      {previewAddons.length > 0 && (
        <div className="card" style={{ marginBottom: '24px' }}>
          <div className="card-header">
            <h3 className="card-title">Paso 2: Seleccionar Addons a Migrar</h3>
            <div style={{ display: 'flex', alignItems: 'center', gap: '16px' }}>
              <span style={{ fontSize: '0.875rem', color: 'var(--text-muted)' }}>
                {previewAddons.length} addons encontrados
              </span>
              <label style={{ display: 'flex', alignItems: 'center', gap: '8px', cursor: 'pointer', fontSize: '0.875rem' }}>
                <input
                  type="checkbox"
                  checked={selectedUuids.length === previewAddons.length && previewAddons.length > 0}
                  onChange={toggleAll}
                />
                <span>Seleccionar todos</span>
              </label>
            </div>
          </div>
          <div className="card-content" style={{ padding: '24px' }}>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(350px, 1fr))', gap: '12px' }}>
              {previewAddons.map(addon => (
                <label 
                  key={addon.uuid}
                  style={{ 
                    display: 'flex', 
                    alignItems: 'center', 
                    gap: '12px',
                    padding: '12px 16px',
                    border: `1px solid ${selectedUuids.includes(addon.uuid) ? 'var(--color-primary)' : 'var(--glass-border)'}`,
                    borderRadius: '8px',
                    background: selectedUuids.includes(addon.uuid) ? 'var(--color-primary-light)' : 'var(--glass-bg)',
                    cursor: 'pointer',
                    transition: 'all 0.2s ease'
                  }}
                >
                  <input
                    type="checkbox"
                    checked={selectedUuids.includes(addon.uuid)}
                    onChange={() => toggleUuid(addon.uuid)}
                    style={{ width: '18px', height: '18px', accentColor: 'var(--color-primary)' }}
                  />
                  <div className={`stat-icon ${addon.addon_type === 'behavior_pack' ? 'green' : addon.addon_type === 'resource_pack' ? 'cyan' : addon.addon_type === 'both' ? 'purple' : 'orange'}`} style={{ width: '32px', height: '32px', flexShrink: 0 }}>
                    {addon.addon_type === 'behavior_pack' && <Package size={16} />}
                    {addon.addon_type === 'resource_pack' && <FileJson size={16} />}
                    {addon.addon_type === 'both' && <> <Package size={16} /> <FileJson size={16} /> </>}
                    {addon.addon_type === 'unknown' && <Database size={16} />}
                  </div>
                  <div style={{ flex: 1, minWidth: 0 }}>
                    <div style={{ fontWeight: 500, whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                      {addon.name}
                    </div>
                    <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)', display: 'flex', gap: '16px', flexWrap: 'wrap' }}>
                      <span>v{addon.version}</span>
                      <span>{addon.addon_type === 'behavior_pack' ? 'Behavior Pack' : addon.addon_type === 'resource_pack' ? 'Resource Pack' : addon.addon_type === 'both' ? 'BP + RP' : 'Desconocido'}</span>
                      <span style={{ fontFamily: 'monospace' }}>{addon.uuid.substring(0, 8)}...</span>
                    </div>
                  </div>
                  <span className={`badge badge-${addon.addon_type === 'behavior_pack' ? 'success' : addon.addon_type === 'resource_pack' ? 'info' : addon.addon_type === 'both' ? 'purple' : 'warning'}`} style={{ fontSize: '0.625rem' }}>
                    {addon.source === 'migration_legacy' ? 'Legacy (_BP/_RP)' : 'Estándar'}
                  </span>
                </label>
              ))}
            </div>
          </div>
        </div>
      )}

      {/* Step 3: Run Migration */}
      {previewAddons.length > 0 && (
        <div className="card" style={{ marginBottom: '24px' }}>
          <div className="card-header">
            <h3 className="card-title">Paso 3: Ejecutar Migración</h3>
          </div>
          <div className="card-content" style={{ padding: '24px' }}>
            <div style={{ display: 'flex', flexDirection: 'column', gap: '16px', alignItems: 'center' }}>
              <div style={{ 
                background: 'var(--color-surface)', 
                border: '1px solid var(--glass-border)', 
                borderRadius: '12px', 
                padding: '24px',
                textAlign: 'center',
                maxWidth: '600px',
                width: '100%'
              }}>
                <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', gap: '12px', marginBottom: '16px' }}>
                  <div className="stat-icon cyan" style={{ width: '48px', height: '48px' }}>
                    <ArrowRight size={24} />
                  </div>
                  <div>
                    <div style={{ fontWeight: 600, fontSize: '1.125rem' }}>Listo para migrar</div>
                    <div style={{ color: 'var(--text-secondary)', fontSize: '0.875rem' }}>
                      {selectedUuids.length} addon{selectedUuids.length !== 1 ? 's' : ''} seleccionado{selectedUuids.length !== 1 ? 's' : ''}
                    </div>
                  </div>
                </div>
                
                <div style={{ 
                  background: 'var(--color-primary-light)', 
                  border: '1px solid var(--color-primary)', 
                  borderRadius: '8px', 
                  padding: '16px',
                  marginBottom: '16px',
                  textAlign: 'left'
                }}>
                  <div style={{ display: 'flex', alignItems: 'flex-start', gap: '8px', marginBottom: '8px' }}>
                    <Info size={18} style={{ color: 'var(--color-primary)', flexShrink: 0, marginTop: '2px' }} />
                    <div style={{ fontSize: '0.875rem', color: 'var(--text-secondary)', lineHeight: 1.6 }}>
                      <strong>Qué hará la migración:</strong>
                      <ul style={{ marginTop: '8px', paddingLeft: '20px' }}>
                        <li>Copia los addons seleccionados a la carpeta <code>addons/</code> del servidor</li>
                        <li>Registra los addons en la base de datos de SERVER BEDROCK INTERFACE</li>
                        <li>Crea un backup completo en <code>%LOCALAPPDATA%\\SERVER BEDROCK INTERFACE\\Backups\\</code></li>
                        <li>Genera reporte <code>SERVER_BEDROCK_INTERFACE_ADDONS_ANTERIORES.txt</code> en el Escritorio</li>
                        <li>Los addons originales permanecen intactos en sus ubicaciones actuales</li>
                      </ul>
                    </div>
                  </div>
                </div>
              </div>

              <button 
                className="btn btn-primary"
                onClick={handleMigrate}
                disabled={migrating || selectedUuids.length === 0}
                style={{ padding: '16px 48px', fontSize: '1rem', minWidth: '280px' }}
              >
                {migrating ? (
                  <>
                    <RotateCcw size={20} className="animate-spin" />
                    <span style={{ marginLeft: '8px' }}>Migrando addons...</span>
                  </>
                ) : (
                  <>
                    <Database size={20} />
                    <span style={{ marginLeft: '8px' }}>Ejecutar Migración</span>
                  </>
                )}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Migration Result */}
      {migrationResult && showDetails && (
        <div className="card" style={{ marginBottom: '24px', borderLeft: `4px solid ${migrationResult.success ? 'var(--color-success)' : 'var(--color-danger)'}` }}>
          <div className="card-header" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
            <h3 className="card-title">Resultado de la Migración</h3>
            <button className="btn btn-secondary btn-sm" onClick={() => { setShowDetails(false); setMigrationResult(null); }}>
              <X size={16} />
              <span>Cerrar</span>
            </button>
          </div>
          <div className="card-content" style={{ padding: '24px' }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: '12px', marginBottom: '20px' }}>
              {migrationResult.success ? (
                <CheckCircle size={24} style={{ color: 'var(--color-success)' }} />
              ) : (
                <AlertCircle size={24} style={{ color: 'var(--color-danger)' }} />
              )}
              <div>
                <div style={{ fontWeight: 600, fontSize: '1rem' }}>
                  {migrationResult.success ? 'Migración completada exitosamente' : 'Error en la migración'}
                </div>
                <div style={{ fontSize: '0.875rem', color: 'var(--text-secondary)' }}>
                  {migrationResult.addons_found.length} addons procesados
                </div>
              </div>
            </div>

            {migrationResult.warnings.length > 0 && (
              <div style={{ marginBottom: '20px', padding: '16px', background: 'var(--color-warning-light)', border: '1px solid var(--color-warning)', borderRadius: '8px' }}>
                <div style={{ display: 'flex', alignItems: 'flex-start', gap: '8px' }}>
                  <AlertCircle size={18} style={{ color: 'var(--color-warning)', flexShrink: 0 }} />
                  <div style={{ fontSize: '0.875rem', color: 'var(--text-secondary)' }}>
                    <strong>Advertencias:</strong>
                    <ul style={{ marginTop: '8px', paddingLeft: '20px' }}>
                      {migrationResult.warnings.map((w: string, i: number) => (
                        <li key={i}>{w}</li>
                      ))}
                    </ul>
                  </div>
                </div>
              </div>
            )}

            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(250px, 1fr))', gap: '16px', marginBottom: '20px' }}>
              <div style={{ background: 'var(--color-surface)', border: '1px solid var(--glass-border)', borderRadius: '8px', padding: '16px' }}>
                <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)', marginBottom: '4px' }}>BACKUP CREADO EN</div>
                <div style={{ display: 'flex', alignItems: 'center', gap: '8px', fontSize: '0.875rem', fontFamily: 'monospace', wordBreak: 'break-all' }}>
                  {migrationResult.backup_path}
                  <button className="btn btn-secondary btn-sm btn-icon" onClick={() => copyToClipboard(migrationResult.backup_path)} title="Copiar ruta">
                    <Copy size={14} />
                  </button>
                </div>
              </div>
              <div style={{ background: 'var(--color-surface)', border: '1px solid var(--glass-border)', borderRadius: '8px', padding: '16px' }}>
                <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)', marginBottom: '4px' }}>REPORTE EN ESCRITORIO</div>
                <div style={{ display: 'flex', alignItems: 'center', gap: '8px', fontSize: '0.875rem', fontFamily: 'monospace', wordBreak: 'break-all' }}>
                  {migrationResult.report_path}
                  <button className="btn btn-secondary btn-sm btn-icon" onClick={() => copyToClipboard(migrationResult.report_path)} title="Copiar ruta">
                    <Copy size={14} />
                  </button>
                </div>
              </div>
            </div>

            {migrationResult.addons_found.length > 0 && (
              <div style={{ borderTop: '1px solid var(--glass-border)', paddingTop: '20px' }}>
                <h4 style={{ fontSize: '0.875rem', fontWeight: 600, marginBottom: '12px', color: 'var(--text-secondary)' }}>
                  Addons Migrados
                </h4>
                <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(300px, 1fr))', gap: '8px' }}>
                  {migrationResult.addons_found.map((addon: any) => (
                    <div 
                      key={addon.uuid}
                      style={{ 
                        display: 'flex', 
                        alignItems: 'center', 
                        gap: '8px',
                        padding: '8px 12px',
                        background: 'var(--glass-bg)',
                        border: '1px solid var(--glass-border)',
                        borderRadius: '6px',
                        fontSize: '0.875rem'
                      }}
                    >
                      <div className={`stat-icon ${addon.addon_type === 'behavior_pack' ? 'green' : addon.addon_type === 'resource_pack' ? 'cyan' : 'purple'}`} style={{ width: '24px', height: '24px' }}>
                        {addon.addon_type === 'behavior_pack' && <Package size={12} />}
                        {addon.addon_type === 'resource_pack' && <FileJson size={12} />}
                        {addon.addon_type === 'both' && <> <Package size={12} /> <FileJson size={12} /> </>}
                      </div>
                      <div style={{ flex: 1, minWidth: 0, whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                        {addon.name} <span style={{ color: 'var(--text-muted)' }}>v{addon.version}</span>
                      </div>
                      <span className="badge badge-info" style={{ fontSize: '0.625rem' }}>
                        {addon.source === 'migration_legacy' ? 'Legacy' : 'Estándar'}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {/* Info Card */}
      <div className="card" style={{ borderLeft: '4px solid var(--color-info)' }}>
        <div className="card-content" style={{ padding: '24px' }}>
          <div style={{ display: 'flex', alignItems: 'flex-start', gap: '12px' }}>
            <Info size={24} style={{ color: 'var(--color-info)', flexShrink: 0 }} />
            <div>
              <h4 style={{ fontSize: '1rem', fontWeight: 600, marginBottom: '12px' }}>Información sobre la migración</h4>
              <ul style={{ lineHeight: 1.8, color: 'var(--text-secondary)', fontSize: '0.875rem', paddingLeft: '20px' }}>
                <li>La migración escanea las carpetas <code>behavior_packs</code>, <code>resource_packs</code> y carpetas que terminan en <code>_BP</code> o <code>_RP</code> en el directorio del servidor</li>
                <li>Analiza el <code>manifest.json</code> de cada addon para extraer nombre, UUID, versión y dependencias</li>
                <li>Los addons se copian a la carpeta <code>addons/</code> del servidor (se crea si no existe)</li>
                <li>Se crea un backup completo antes de cualquier cambio</li>
                <li>Se genera un reporte detallado en el Escritorio (<code>SERVER_BEDROCK_INTERFACE_ADDONS_ANTERIORES.txt</code>)</li>
                <li>Los addons originales <strong>no se eliminan ni modifican</strong></li>
                <li>Después de migrar, puedes activar/desactivar los addons desde la página de Addons</li>
              </ul>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}