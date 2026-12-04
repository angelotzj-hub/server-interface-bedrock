import { useState } from 'react';
import { useAppStore } from '../store';
import {
  RotateCcw, FolderOpen,
  Globe, Database,
  Search, MoreVertical, X,
  FileText
} from 'lucide-react';
import { formatBytes, formatDate } from '../utils/helpers';

export function WorldsPage() {
  const { worlds, createWorldBackup, openWorldFolder, scanWorlds, selectWorldDirectory, selectMcworldFile } = useAppStore();
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedWorld, setSelectedWorld] = useState<string | null>(null);
  const [showDetails, setShowDetails] = useState(false);
  const [creatingBackup, setCreatingBackup] = useState(false);
  const [importingWorld, setImportingWorld] = useState(false);

  const filteredWorlds = worlds.filter(world => 
    world.name.toLowerCase().includes(searchQuery.toLowerCase())
  );

  const handleImportWorld = async () => {
    setImportingWorld(true);
    try {
      const path = await selectWorldDirectory();
      if (path) {
        // Trigger scan to pick up the new world
        await scanWorlds();
      }
    } catch (error) {
      console.error('Failed to import world directory:', error);
    } finally {
      setImportingWorld(false);
    }
  };

  const handleImportMcworld = async () => {
    setImportingWorld(true);
    try {
      const path = await selectMcworldFile();
      if (path) {
        // Notify user that mcworld import requires manual extraction
        // The path is returned for further processing
        console.log('Mcworld file selected:', path);
      }
    } catch (error) {
      console.error('Failed to import mcworld:', error);
    } finally {
      setImportingWorld(false);
    }
  };

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '24px', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: '700', marginBottom: '4px' }}>Gestión de Mundos</h2>
          <p style={{ color: 'var(--text-secondary)' }}>Administra los mundos de tu servidor Bedrock</p>
        </div>
        
        <div style={{ display: 'flex', gap: '12px' }}>
          <button className="btn btn-secondary" onClick={scanWorlds} disabled={creatingBackup || importingWorld}>
            <RotateCcw size={18} />
            <span>Escanear Mundos</span>
          </button>
          <button className="btn btn-secondary" onClick={handleImportWorld} disabled={creatingBackup || importingWorld}>
            <FolderOpen size={18} />
            <span>Importar Carpeta</span>
          </button>
          <button className="btn btn-secondary" onClick={handleImportMcworld} disabled={creatingBackup || importingWorld}>
            <FileText size={18} />
            <span>Importar .mcworld</span>
          </button>
        </div>
      </div>

      {/* Search */}
      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-content" style={{ padding: '16px 24px' }}>
          <div style={{ display: 'flex', gap: '16px', flexWrap: 'wrap', alignItems: 'center' }}>
            <div style={{ position: 'relative', flex: 1, minWidth: '250px' }}>
              <Search className="icon" style={{ position: 'absolute', left: '12px', top: '50%', transform: 'translateY(-50%)', color: 'var(--text-muted)' }} size={18} />
              <input
                type="text"
                placeholder="Buscar mundos por nombre..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                className="form-input"
                style={{ paddingLeft: '44px' }}
              />
            </div>
            <span style={{ color: 'var(--text-muted)', fontSize: '0.875rem' }}>
              {filteredWorlds.length} de {worlds.length} mundos
            </span>
          </div>
        </div>
      </div>

      {/* Worlds Table */}
      <div className="card">
        <div className="table-container">
          <table className="table">
            <thead>
              <tr>
                <th style={{ width: '40px' }}></th>
                <th>Nombre</th>
                <th>Estado</th>
                <th>Tamaño</th>
                <th>Modo de Juego</th>
                <th>Dificultad</th>
                <th>Última Modificación</th>
                <th style={{ width: '140px' }}>Acciones</th>
              </tr>
            </thead>
            <tbody>
              {filteredWorlds.length === 0 ? (
                <tr>
                  <td colSpan={8} style={{ textAlign: 'center', padding: '48px' }}>
                    <div className="empty-state">
                      <Globe size={64} className="empty-state-icon" />
                      <h3 className="empty-state-title">No hay mundos</h3>
                      <p className="empty-state-text">
                        {worlds.length === 0 
                          ? 'No se han detectado mundos. Asegúrate de tener un servidor configurado y haz clic en "Escanear Mundos".'
                          : 'No se encontraron mundos que coincidan con tu búsqueda.'
                        }
                      </p>
                    </div>
                  </td>
                </tr>
              ) : (
                filteredWorlds.map(world => (
                  <tr key={world.id} style={{ opacity: selectedWorld && selectedWorld !== world.id ? 0.5 : 1 }}>
                    <td>
                      <input
                        type="checkbox"
                        checked={selectedWorld === world.id}
                        onChange={(e) => setSelectedWorld(e.target.checked ? world.id : null)}
                        onClick={(e) => e.stopPropagation()}
                      />
                    </td>
                    <td>
                      <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
                        <div className="stat-icon cyan" style={{ width: '32px', height: '32px' }}>
                          <Globe size={16} />
                        </div>
                        <div>
                          <div style={{ fontWeight: 500 }}>{world.name}</div>
                          {world.is_active && <span className="badge badge-running" style={{ fontSize: '0.625rem' }}>Activo</span>}
                        </div>
                      </div>
                    </td>
                    <td>
                      <span className={world.is_active ? 'badge badge-running' : 'badge badge-stopped'}>
                        {world.is_active ? 'Activo' : 'Inactivo'}
                      </span>
                    </td>
                    <td>{formatBytes(world.size_bytes)}</td>
                    <td>{world.game_mode || 'N/A'}</td>
                    <td>{world.difficulty || 'N/A'}</td>
                    <td>{formatDate(world.updated_at)}</td>
                    <td>
                      <div style={{ display: 'flex', gap: '4px' }}>
                        <button
                          className="btn btn-secondary btn-sm btn-icon"
                          onClick={(e) => { e.stopPropagation(); openWorldFolder(world.id); }}
                          title="Abrir carpeta"
                        >
                          <FolderOpen size={16} />
                        </button>
                        <button
                          className="btn btn-primary btn-sm btn-icon"
                          onClick={(e) => { e.stopPropagation(); setCreatingBackup(true); createWorldBackup(world.id).then(() => setCreatingBackup(false)); }}
                          disabled={creatingBackup}
                          title="Crear backup"
                        >
                          {creatingBackup ? <RotateCcw size={16} className="animate-spin" /> : <Database size={16} />}
                        </button>
                        <button
                          className="btn btn-secondary btn-sm btn-icon"
                          onClick={(e) => { e.stopPropagation(); setSelectedWorld(world.id); setShowDetails(true); }}
                          title="Ver detalles"
                        >
                          <MoreVertical size={16} />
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

      {/* World Details Modal */}
      {showDetails && selectedWorld && (
        <div className="modal-overlay" onClick={() => { setShowDetails(false); setSelectedWorld(null); }}>
          <div className="modal" style={{ maxWidth: '700px' }} onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <h3 className="modal-title">Detalles del Mundo</h3>
              <button className="modal-close" onClick={() => { setShowDetails(false); setSelectedWorld(null); }}>
                <X size={20} />
              </button>
            </div>
            <div className="modal-body">
              {(() => {
                const world = worlds.find(w => w.id === selectedWorld);
                if (!world) return null;
                return (
                  <div>
                    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: '16px' }}>
                      <div>
                        <div className="form-label">Nombre</div>
                        <div style={{ fontWeight: 500 }}>{world.name}</div>
                      </div>
                      <div>
                        <div className="form-label">Estado</div>
                        <span className={world.is_active ? 'badge badge-running' : 'badge badge-stopped'}>
                          {world.is_active ? 'Activo' : 'Inactivo'}
                        </span>
                      </div>
                      <div>
                        <div className="form-label">Tamaño</div>
                        <div>{formatBytes(world.size_bytes)}</div>
                      </div>
                      <div>
                        <div className="form-label">Modo de Juego</div>
                        <div>{world.game_mode || 'N/A'}</div>
                      </div>
                      <div>
                        <div className="form-label">Dificultad</div>
                        <div>{world.difficulty || 'N/A'}</div>
                      </div>
                      <div>
                        <div className="form-label">Tipo de Nivel</div>
                        <div>{world.level_type || 'N/A'}</div>
                      </div>
                      <div>
                        <div className="form-label">Semilla</div>
                        <div style={{ fontFamily: 'monospace', fontSize: '0.75rem' }}>{world.seed || 'N/A'}</div>
                      </div>
                      <div>
                        <div className="form-label">Versión</div>
                        <div>{world.version || 'N/A'}</div>
                      </div>
                      <div style={{ gridColumn: '1 / -1' }}>
                        <div className="form-label">Ruta</div>
                        <div style={{ fontFamily: 'monospace', fontSize: '0.75rem', wordBreak: 'break-all', color: 'var(--text-secondary)' }}>{world.path}</div>
                      </div>
                      <div style={{ gridColumn: '1 / -1' }}>
                        <div className="form-label">Creado</div>
                        <div>{formatDate(world.created_at)}</div>
                      </div>
                      <div style={{ gridColumn: '1 / -1' }}>
                        <div className="form-label">Última modificación</div>
                        <div>{formatDate(world.updated_at)}</div>
                      </div>
                    </div>
                  </div>
                );
              })()}
            </div>
            <div className="modal-footer">
              <button className="btn btn-secondary" onClick={() => { setShowDetails(false); setSelectedWorld(null); }}>Cerrar</button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}