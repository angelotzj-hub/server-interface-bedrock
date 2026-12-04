import { useState } from 'react';
import { useAppStore } from '../store';
import { 
  Trash2, Check, X, Package, Upload, Search, 
  Info, Box, FileJson, RefreshCw
} from 'lucide-react';
import { getAddonTypeLabel, getAddonTypeColor } from '../utils/helpers';

export function AddonsPage() {
  const { addons, uninstallAddon, activateAddon, deactivateAddon, importAddonFiles, checkDependencies, scanAddonsDirectory } = useAppStore();
  const [searchQuery, setSearchQuery] = useState('');
  const [typeFilter, setTypeFilter] = useState<'all' | 'behavior_pack' | 'resource_pack' | 'both'>('all');
  const [showImportModal, setShowImportModal] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [selectedAddon, setSelectedAddon] = useState<string | null>(null);
  const [showDetails, setShowDetails] = useState(false);
  const [scanning, setScanning] = useState(false);

  const filteredAddons = addons.filter(addon => {
    const matchesSearch = addon.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
                         addon.uuid.toLowerCase().includes(searchQuery.toLowerCase());
    const matchesType = typeFilter === 'all' || addon.addon_type === typeFilter;
    return matchesSearch && matchesType;
  });

  const handleDragOver = (e: React.DragEvent) => {
    e.preventDefault();
    setDragging(true);
  };

  const handleDragLeave = (e: React.DragEvent) => {
    e.preventDefault();
    setDragging(false);
  };

  const handleDrop = async (e: React.DragEvent) => {
    e.preventDefault();
    setDragging(false);
    
    const files = Array.from(e.dataTransfer.files);
    const filePaths = files.map(f => (f as any).path).filter(Boolean);
    
    if (filePaths.length > 0) {
      const results = await importAddonFiles(filePaths);
      results.forEach(result => {
        if (!result.success) {
          console.error('Import failed:', result.error);
        }
      });
    }
  };

  const handleFileSelect = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const files = Array.from(e.target.files || []);
    const filePaths = files.map(f => (f as any).path).filter(Boolean);
    
    if (filePaths.length > 0) {
      const results = await importAddonFiles(filePaths);
      results.forEach(result => {
        if (!result.success) {
          console.error('Import failed:', result.error);
        }
      });
    }
    e.target.value = '';
  };

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '24px', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: '700', marginBottom: '4px' }}>Gestión de Addons</h2>
          <p style={{ color: 'var(--text-secondary)' }}>Instala, activa y gestiona tus Behavior Packs y Resource Packs</p>
        </div>
        
        <div style={{ display: 'flex', gap: '12px' }}>
          <button className="btn btn-secondary" onClick={() => setShowImportModal(true)}>
            <Upload size={18} />
            <span>Importar Archivos</span>
          </button>
          <button className="btn btn-secondary" onClick={async () => { setScanning(true); await scanAddonsDirectory(); setScanning(false); }} disabled={scanning}>
            <RefreshCw size={18} className={scanning ? 'animate-spin' : ''} />
            <span>Escanear Directorio</span>
          </button>
          <div
            className={`drop-zone ${dragging ? 'active' : ''}`}
            onDragOver={handleDragOver}
            onDragLeave={handleDragLeave}
            onDrop={handleDrop}
            style={{ minWidth: '200px', padding: '12px 24px' }}
          >
            <input type="file" multiple accept=".mcaddon,.mcpack,.zip" onChange={handleFileSelect} style={{ display: 'none' }} ref={(el) => { if (el) el.id = 'file-input'; }} />
            <Upload className="drop-zone-icon" size={24} />
            <div className="drop-zone-title">Arrastra archivos aquí</div>
            <div className="drop-zone-text">.mcaddon, .mcpack, .zip</div>
          </div>
        </div>
      </div>

      {/* Search and Filter */}
      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-content" style={{ padding: '16px 24px' }}>
          <div style={{ display: 'flex', gap: '16px', flexWrap: 'wrap', alignItems: 'center' }}>
            <div style={{ position: 'relative', flex: 1, minWidth: '250px' }}>
              <Search className="icon" style={{ position: 'absolute', left: '12px', top: '50%', transform: 'translateY(-50%)', color: 'var(--text-muted)' }} size={18} />
              <input
                type="text"
                placeholder="Buscar addons por nombre o UUID..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                className="form-input"
                style={{ paddingLeft: '44px' }}
              />
            </div>
            <select value={typeFilter} onChange={(e) => setTypeFilter(e.target.value as any)} className="form-select" style={{ minWidth: '180px' }}>
              <option value="all">Todos los tipos</option>
              <option value="behavior_pack">Behavior Packs</option>
              <option value="resource_pack">Resource Packs</option>
              <option value="both">Ambos (BP + RP)</option>
            </select>
            <span style={{ color: 'var(--text-muted)', fontSize: '0.875rem' }}>
              {filteredAddons.length} de {addons.length} addons
            </span>
          </div>
        </div>
      </div>

      {/* Addons Table */}
      <div className="card">
        <div className="table-container">
          <table className="table">
            <thead>
              <tr>
                <th style={{ width: '40px' }}></th>
                <th>Nombre</th>
                <th>Tipo</th>
                <th>Versión</th>
                <th>UUID</th>
                <th>Dependencias</th>
                <th>Estado</th>
                <th style={{ width: '120px' }}>Acciones</th>
              </tr>
            </thead>
            <tbody>
              {filteredAddons.length === 0 ? (
                <tr>
                  <td colSpan={8} style={{ textAlign: 'center', padding: '48px' }}>
                    <div className="empty-state">
                      <Package size={64} className="empty-state-icon" />
                      <h3 className="empty-state-title">No hay addons</h3>
                      <p className="empty-state-text">
                        {addons.length === 0 
                          ? 'Importa tus primeros addons usando el botón "Importar Archivos" o arrastrando archivos .mcaddon/.mcpack aquí.'
                          : 'No se encontraron addons que coincidan con tu búsqueda.'
                        }
                      </p>
                    </div>
                  </td>
                </tr>
              ) : (
                filteredAddons.map(addon => (
                  <tr key={addon.id} style={{ opacity: selectedAddon && selectedAddon !== addon.id ? 0.5 : 1 }}>
                    <td>
                      <input
                        type="checkbox"
                        checked={selectedAddon === addon.id}
                        onChange={(e) => setSelectedAddon(e.target.checked ? addon.id : null)}
                        onClick={(e) => e.stopPropagation()}
                      />
                    </td>
                    <td>
                      <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
                        <div className={`stat-icon ${getAddonTypeColor(addon.addon_type)}`} style={{ width: '32px', height: '32px' }}>
                          {addon.addon_type === 'behavior_pack' && <Box size={16} />}
                          {addon.addon_type === 'resource_pack' && <FileJson size={16} />}
                          {addon.addon_type === 'both' && <> <Box size={16} /> <FileJson size={16} /> </>}
                        </div>
                        <div>
                          <div style={{ fontWeight: 500 }}>{addon.name}</div>
                          <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>
                            {addon.source ? `Fuente: ${addon.source}` : 'Origen desconocido'}
                          </div>
                        </div>
                      </div>
                    </td>
                    <td>
                      <span className={`badge badge-${getAddonTypeColor(addon.addon_type)}`}>
                        {getAddonTypeLabel(addon.addon_type)}
                      </span>
                    </td>
                    <td>{addon.version}</td>
                    <td style={{ fontFamily: 'monospace', fontSize: '0.75rem', color: 'var(--text-secondary)' }}>
                      {addon.uuid.substring(0, 8)}...
                    </td>
                    <td>
                      {addon.dependencies.length === 0 ? (
                        <span style={{ color: 'var(--text-muted)', fontSize: '0.75rem' }}>Ninguna</span>
                      ) : (
                        <div style={{ display: 'flex', flexWrap: 'wrap', gap: '4px' }}>
                          {addon.dependencies.slice(0, 3).map((dep, i) => (
                            <span key={i} className="badge badge-purple" style={{ fontSize: '0.625rem' }}>
                              {dep.substring(0, 8)}...
                            </span>
                          ))}
                          {addon.dependencies.length > 3 && (
                            <span className="badge badge-info" style={{ fontSize: '0.625rem' }}>
                              +{addon.dependencies.length - 3} más
                            </span>
                          )}
                        </div>
                      )}
                    </td>
                    <td>
                      <span className={addon.is_active ? 'badge badge-running' : 'badge badge-stopped'}>
                        {addon.is_active ? 'Activo' : 'Inactivo'}
                      </span>
                    </td>
                    <td>
                      <div style={{ display: 'flex', gap: '4px' }}>
                        {!addon.is_active ? (
                          <button
                            className="btn btn-primary btn-sm btn-icon"
                            onClick={(e) => { e.stopPropagation(); activateAddon(addon.id); }}
                            title="Activar"
                          >
                            <Check size={16} />
                          </button>
                        ) : (
                          <button
                            className="btn btn-secondary btn-sm btn-icon"
                            onClick={(e) => { e.stopPropagation(); deactivateAddon(addon.id); }}
                            title="Desactivar"
                          >
                            <X size={16} />
                          </button>
                        )}
                        <button
                          className="btn btn-secondary btn-sm btn-icon"
                          onClick={(e) => { e.stopPropagation(); checkDependencies(addon.id); }}
                          title="Verificar dependencias"
                        >
                          <Info size={16} />
                        </button>
                        <button
                          className="btn btn-danger btn-sm btn-icon"
                          onClick={(e) => { e.stopPropagation(); if (confirm(`¿Eliminar "${addon.name}"?`)) uninstallAddon(addon.id, true); }}
                          title="Desinstalar"
                        >
                          <Trash2 size={16} />
                        </button>
                      </div>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </div>

      {/* Import Modal */}
      {showImportModal && (
        <div className="modal-overlay" onClick={() => setShowImportModal(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <h3 className="modal-title">Importar Addons</h3>
              <button className="modal-close" onClick={() => setShowImportModal(false)}><X size={20} /></button>
            </div>
            <div className="modal-body">
              <div
                className={`drop-zone ${dragging ? 'active' : ''}`}
                onDragOver={handleDragOver}
                onDragLeave={handleDragLeave}
                onDrop={handleDrop}
              >
                <input type="file" multiple accept=".mcaddon,.mcpack,.zip" onChange={handleFileSelect} style={{ display: 'none' }} id="modal-file-input" />
                <label htmlFor="modal-file-input" style={{ cursor: 'pointer' }}>
                  <Upload className="drop-zone-icon" size={48} />
                  <div className="drop-zone-title">Arrastra archivos aquí o haz clic para seleccionar</div>
                  <div className="drop-zone-text">Formatos soportados: .mcaddon, .mcpack, .zip</div>
                </label>
              </div>
              <div style={{ marginTop: '16px', padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', fontSize: '0.875rem', color: 'var(--text-secondary)' }}>
                <strong>Información:</strong>
                <ul style={{ marginTop: '8px', paddingLeft: '20px' }}>
                  <li>Los archivos <code>.mcaddon</code> pueden contener múltiples packs (BP + RP)</li>
                  <li>Los archivos <code>.mcpack</code> contienen un solo pack (BP o RP)</li>
                  <li>Se analizará el <code>manifest.json</code> para detectar tipo, versión y dependencias</li>
                  <li>Los addons se instalarán en la carpeta de addons del servidor configurado</li>
                </ul>
              </div>
            </div>
            <div className="modal-footer">
              <button className="btn btn-secondary" onClick={() => setShowImportModal(false)}>Cancelar</button>
            </div>
          </div>
        </div>
      )}

      {/* Addon Details Modal */}
      {showDetails && selectedAddon && (
        <div className="modal-overlay" onClick={() => { setShowDetails(false); setSelectedAddon(null); }}>
          <div className="modal" style={{ maxWidth: '700px' }} onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <h3 className="modal-title">Detalles del Addon</h3>
              <button className="modal-close" onClick={() => { setShowDetails(false); setSelectedAddon(null); }}><X size={20} /></button>
            </div>
            <div className="modal-body">
              {(() => {
                const addon = addons.find(a => a.id === selectedAddon);
                if (!addon) return null;
                return (
                  <div>
                    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: '16px' }}>
                      <div>
                        <div className="form-label">Nombre</div>
                        <div style={{ fontWeight: 500 }}>{addon.name}</div>
                      </div>
                      <div>
                        <div className="form-label">Tipo</div>
                        <span className={`badge badge-${getAddonTypeColor(addon.addon_type)}`}>{getAddonTypeLabel(addon.addon_type)}</span>
                      </div>
                      <div>
                        <div className="form-label">Versión</div>
                        <div style={{ fontFamily: 'monospace' }}>{addon.version}</div>
                      </div>
                      <div>
                        <div className="form-label">UUID</div>
                        <div style={{ fontFamily: 'monospace', fontSize: '0.75rem', wordBreak: 'break-all' }}>{addon.uuid}</div>
                      </div>
                      <div>
                        <div className="form-label">Fuente</div>
                        <div>{addon.source || 'Desconocida'}</div>
                      </div>
                      <div style={{ gridColumn: '1 / -1' }}>
                        <div className="form-label">Dependencias</div>
                        {addon.dependencies.length === 0 ? (
                          <span style={{ color: 'var(--text-muted)' }}>Ninguna</span>
                        ) : (
                          <div style={{ display: 'flex', flexWrap: 'wrap', gap: '8px' }}>
                            {addon.dependencies.map((dep, i) => (
                              <span key={i} className="badge badge-purple">{dep}</span>
                            ))}
                          </div>
                        )}
                      </div>
                      <div style={{ gridColumn: '1 / -1' }}>
                        <div className="form-label">Ruta de instalación</div>
                        <div style={{ fontFamily: 'monospace', fontSize: '0.75rem', wordBreak: 'break-all', color: 'var(--text-secondary)' }}>{addon.file_path}</div>
                      </div>
                    </div>
                  </div>
                );
              })()}
            </div>
            <div className="modal-footer">
              <button className="btn btn-secondary" onClick={() => { setShowDetails(false); setSelectedAddon(null); }}>Cerrar</button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}