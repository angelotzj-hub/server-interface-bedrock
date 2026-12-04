import { useState, useEffect } from 'react';
import { useAppStore } from '../store';
import type { CurseForgeCategory } from '../types';
import { 
  Search, Download, Info, ExternalLink, ChevronLeft, ChevronRight,
  Package, FileJson, X
} from 'lucide-react';

export function CurseForgePage() {
  const { 
    curseforgeCategories, 
    setCurseforgeCategories, 
    curseforgeSearchMods, 
    curseforgeGetMod,
    curseforgeDownloadMod,
    addNotification 
  } = useAppStore();
  
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedCategory, setSelectedCategory] = useState<number | null>(null);
  const [gameVersion, setGameVersion] = useState('');
  const [mods, setMods] = useState<any[]>([]);
  const [pagination, setPagination] = useState({ index: 0, page_size: 20, total_count: 0, result_count: 0 });
  const [loading, setLoading] = useState(false);
  const [selectedMod, setSelectedMod] = useState<any>(null);
  const [showModDetails, setShowModDetails] = useState(false);

  // Load categories on mount
  useEffect(() => {
    loadCategories();
  }, []);

  const loadCategories = async () => {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const categories = await invoke<CurseForgeCategory[]>('curseforge_get_categories');
      setCurseforgeCategories(categories);
    } catch (error) {
      console.error('Failed to load categories:', error);
    }
  };

  const searchMods = async (reset = true) => {
    setLoading(true);
    try {
      const index = reset ? 0 : pagination.index + pagination.page_size;
      const result = await curseforgeSearchMods(
        searchQuery || undefined,
        selectedCategory || undefined,
        gameVersion || undefined,
        20,
        index
      );
      
      if (reset) {
        setMods(result.data);
      } else {
        setMods(prev => [...prev, ...result.data]);
      }
      setPagination(result.pagination);
    } catch (error) {
      console.error('Failed to search mods:', error);
      addNotification({
        type: 'error',
        title: 'Error de búsqueda',
        message: 'No se pudieron cargar los addons de CurseForge',
      });
    } finally {
      setLoading(false);
    }
  };

  const handleSearch = () => {
    searchMods(true);
  };

  const handleLoadMore = () => {
    if (pagination.index + pagination.page_size < pagination.total_count) {
      searchMods(false);
    }
  };

  const handleModClick = async (mod: any) => {
    try {
      const fullMod = await curseforgeGetMod(mod.id);
      setSelectedMod(fullMod);
      setShowModDetails(true);
    } catch (error) {
      console.error('Failed to load mod details:', error);
      addNotification({
        type: 'error',
        title: 'Error',
        message: 'No se pudieron cargar los detalles del addon',
      });
    }
  };

  const handleDownload = async (mod: any, file: any) => {
    try {
      const result = await curseforgeDownloadMod(mod.id, file.id);
      if (result.success) {
        addNotification({
          type: 'success',
          title: 'Addon descargado',
          message: `${mod.name} se ha instalado correctamente`,
        });
      } else {
        addNotification({
          type: 'error',
          title: 'Error de descarga',
          message: result.error || 'No se pudo instalar el addon',
        });
      }
    } catch (error) {
      console.error('Failed to download mod:', error);
      addNotification({
        type: 'error',
        title: 'Error de descarga',
        message: 'No se pudo descargar el addon',
      });
    }
  };

  const categoryOptions = curseforgeCategories
    .filter(c => !c.is_class && c.parent_category_id === null)
    .map(c => ({ value: c.id, label: c.name }));

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '24px', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: '700', marginBottom: '4px' }}>Catálogo CurseForge</h2>
          <p style={{ color: 'var(--text-secondary)' }}>Explora e instala addons directamente desde CurseForge</p>
        </div>
      </div>

      {/* Search and Filters */}
      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-content" style={{ padding: '16px 24px' }}>
          <div style={{ display: 'flex', gap: '16px', flexWrap: 'wrap', alignItems: 'center' }}>
            <div style={{ position: 'relative', flex: 1, minWidth: '300px' }}>
              <Search className="icon" style={{ position: 'absolute', left: '12px', top: '50%', transform: 'translateY(-50%)', color: 'var(--text-muted)' }} size={18} />
              <input
                type="text"
                placeholder="Buscar addons por nombre..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                onKeyPress={(e) => e.key === 'Enter' && handleSearch()}
                className="form-input"
                style={{ paddingLeft: '44px' }}
              />
            </div>
            
            <select 
              value={selectedCategory || ''} 
              onChange={(e) => setSelectedCategory(e.target.value ? parseInt(e.target.value) : null)}
              className="form-select"
              style={{ minWidth: '200px' }}
            >
              <option value="">Todas las categorías</option>
              {categoryOptions.map(cat => (
                <option key={cat.value} value={cat.value}>{cat.label}</option>
              ))}
            </select>

            <select 
              value={gameVersion} 
              onChange={(e) => setGameVersion(e.target.value)}
              className="form-select"
              style={{ minWidth: '180px' }}
            >
              <option value="">Todas las versiones</option>
              <option value="1.21">1.21</option>
              <option value="1.20">1.20</option>
              <option value="1.19">1.19</option>
              <option value="1.18">1.18</option>
              <option value="1.17">1.17</option>
            </select>

            <button className="btn btn-primary" onClick={handleSearch} disabled={loading}>
              <Search size={18} className={loading ? 'animate-spin' : ''} />
              <span>{loading ? 'Buscando...' : 'Buscar'}</span>
            </button>
            
            {(selectedCategory || searchQuery || gameVersion) && (
              <button className="btn btn-secondary" onClick={() => { setSearchQuery(''); setSelectedCategory(null); setGameVersion(''); handleSearch(); }}>
                <X size={18} />
                <span>Limpiar filtros</span>
              </button>
            )}
          </div>
        </div>
      </div>

      {/* Mods Grid */}
      <div className="card">
        <div className="card-content" style={{ padding: '24px' }}>
          {mods.length === 0 && !loading ? (
            <div style={{ textAlign: 'center', padding: '64px 24px' }}>
              <Package size={64} className="empty-state-icon" style={{ color: 'var(--text-muted)' }} />
              <h3 className="empty-state-title" style={{ marginTop: '16px', marginBottom: '8px' }}>No hay addons</h3>
              <p className="empty-state-text" style={{ color: 'var(--text-secondary)' }}>
                {searchQuery || selectedCategory || gameVersion 
                  ? 'No se encontraron addons que coincidan con tu búsqueda. Intenta con otros filtros.'
                  : 'Busca addons usando la barra de búsqueda o selecciona una categoría.'
                }
              </p>
            </div>
          ) : (
            <>
              <div style={{ 
                display: 'grid', 
                gridTemplateColumns: 'repeat(auto-fill, minmax(350px, 1fr))', 
                gap: '16px',
                marginBottom: '24px'
              }}>
                {mods.map(mod => (
                  <div 
                    key={mod.id} 
                    className="mod-card"
                    style={{ 
                      border: '1px solid var(--glass-border)', 
                      borderRadius: '12px', 
                      padding: '16px',
                      background: 'var(--glass-bg)',
                      backdropFilter: 'blur(10px)',
                      transition: 'all 0.2s ease',
                      cursor: 'pointer'
                    }}
                    onClick={() => handleModClick(mod)}
                  >
                    <div style={{ display: 'flex', gap: '12px', marginBottom: '12px' }}>
                      <div className="stat-icon cyan" style={{ width: '48px', height: '48px', flexShrink: 0 }}>
                        {mod.categories.some((c: any) => c.name.toLowerCase().includes('behavior')) && <Package size={24} />}
                        {mod.categories.some((c: any) => c.name.toLowerCase().includes('resource')) && <FileJson size={24} />}
                      </div>
                      <div style={{ flex: 1, minWidth: 0 }}>
                        <h4 style={{ fontWeight: 600, fontSize: '1rem', marginBottom: '4px', whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                          {mod.name}
                        </h4>
                        <p style={{ fontSize: '0.75rem', color: 'var(--text-muted)', marginBottom: '4px', whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                          por {mod.authors[0]?.name || 'Desconocido'}
                        </p>
                        <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
                          <span className="badge badge-info" style={{ fontSize: '0.625rem' }}>
                            {mod.download_count.toLocaleString()} descargas
                          </span>
                          {mod.categories.slice(0, 2).map((cat: any) => (
                            <span key={cat.id} className="badge badge-purple" style={{ fontSize: '0.625rem' }}>
                              {cat.name}
                            </span>
                          ))}
                        </div>
                      </div>
                    </div>
                    
                    <p style={{ fontSize: '0.875rem', color: 'var(--text-secondary)', lineHeight: 1.5, display: '-webkit-box', WebkitLineClamp: 3, WebkitBoxOrient: 'vertical', overflow: 'hidden' }}>
                      {mod.summary || 'Sin descripción disponible'}
                    </p>
                    
                    <div style={{ marginTop: '12px', paddingTop: '12px', borderTop: '1px solid var(--glass-border)', display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                      <span style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>
                        Actualizado: {new Date(mod.date_modified).toLocaleDateString('es-ES')}
                      </span>
                      <Info size={16} style={{ color: 'var(--text-muted)' }} />
                    </div>
                  </div>
                ))}
              </div>

              {/* Pagination */}
              {pagination.total_count > pagination.page_size && (
                <div style={{ display: 'flex', justifyContent: 'center', gap: '12px', alignItems: 'center' }}>
                  <button 
                    className="btn btn-secondary" 
                    onClick={() => { 
                      const newIndex = Math.max(0, pagination.index - pagination.page_size);
                      setPagination(prev => ({ ...prev, index: newIndex }));
                      searchMods(true); 
                    }} 
                    disabled={pagination.index === 0}
                  >
                    <ChevronLeft size={18} />
                  </button>
                  
                  <span style={{ color: 'var(--text-secondary)', fontSize: '0.875rem' }}>
                    Página {Math.floor(pagination.index / pagination.page_size) + 1} de {Math.ceil(pagination.total_count / pagination.page_size)}
                    <span style={{ color: 'var(--text-muted)' }}> • {pagination.total_count} resultados</span>
                  </span>
                  
                  <button 
                    className="btn btn-secondary" 
                    onClick={handleLoadMore} 
                    disabled={pagination.index + pagination.page_size >= pagination.total_count}
                  >
                    <ChevronRight size={18} />
                  </button>
                </div>
              )}
            </>
          )}
        </div>
      </div>

      {/* Mod Details Modal */}
      {showModDetails && selectedMod && (
        <div className="modal-overlay" onClick={() => { setShowModDetails(false); setSelectedMod(null); }}>
          <div className="modal" style={{ maxWidth: '900px', maxHeight: '90vh', overflow: 'auto' }} onClick={(e) => e.stopPropagation()}>
            <div className="modal-header" style={{ position: 'sticky', top: 0, background: 'var(--glass-bg)', backdropFilter: 'blur(10px)', zIndex: 10, borderBottom: '1px solid var(--glass-border)' }}>
              <h3 className="modal-title">{selectedMod.name}</h3>
              <button className="modal-close" onClick={() => { setShowModDetails(false); setSelectedMod(null); }}><X size={20} /></button>
            </div>
            <div className="modal-body" style={{ padding: '24px' }}>
              <div style={{ display: 'grid', gridTemplateColumns: '1fr 300px', gap: '24px' }}>
                <div>
                  <div style={{ marginBottom: '16px' }}>
                    <div style={{ display: 'flex', flexWrap: 'wrap', gap: '8px', marginBottom: '12px' }}>
                      {selectedMod.categories.slice(0, 4).map((cat: any) => (
                        <span key={cat.id} className="badge badge-purple">{cat.name}</span>
                      ))}
                    </div>
                    <p style={{ color: 'var(--text-secondary)', lineHeight: 1.6, marginBottom: '16px' }}>
                      {selectedMod.summary || 'Sin descripción disponible'}
                    </p>
                    
                    <div style={{ display: 'flex', flexWrap: 'wrap', gap: '16px', marginBottom: '16px', fontSize: '0.875rem', color: 'var(--text-secondary)' }}>
                      <div><strong>Autor:</strong> {selectedMod.authors[0]?.name || 'Desconocido'}</div>
                      <div><strong>Descargas:</strong> {selectedMod.download_count.toLocaleString()}</div>
                      <div><strong>Creado:</strong> {new Date(selectedMod.date_created).toLocaleDateString('es-ES')}</div>
                      <div><strong>Actualizado:</strong> {new Date(selectedMod.date_modified).toLocaleDateString('es-ES')}</div>
                    </div>

                    <h4 style={{ fontSize: '1rem', fontWeight: 600, marginBottom: '12px' }}>Archivos disponibles</h4>
                    <div style={{ display: 'flex', flexDirection: 'column', gap: '8px', maxHeight: '400px', overflow: 'auto' }}>
                      {selectedMod.latest_files.slice(0, 10).map((file: any) => (
                        <div key={file.id} style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '12px', background: 'var(--color-surface)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
                          <div style={{ flex: 1, minWidth: 0 }}>
                            <div style={{ fontWeight: 500, whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                              {file.display_name}
                            </div>
                            <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)', display: 'flex', gap: '16px', flexWrap: 'wrap' }}>
                              <span>{file.file_length > 0 ? `${(file.file_length / 1024 / 1024).toFixed(2)} MB` : 'Tamaño desconocido'}</span>
                              <span>{file.game_versions.join(', ') || 'Versión no especificada'}</span>
                              <span className={`badge badge-${file.release_type === 1 ? 'success' : file.release_type === 2 ? 'warning' : 'info'}`} style={{ fontSize: '0.625rem' }}>
                                {file.release_type === 1 ? 'Release' : file.release_type === 2 ? 'Beta' : file.release_type === 3 ? 'Alpha' : 'Desconocido'}
                              </span>
                            </div>
                          </div>
                          <button 
                            className="btn btn-primary btn-sm"
                            onClick={(e) => { e.stopPropagation(); handleDownload(selectedMod, file); }}
                          >
                            <Download size={16} />
                            <span>Instalar</span>
                          </button>
                        </div>
                      ))}
                    </div>
                    
                    {selectedMod.latest_files.length > 10 && (
                      <div style={{ marginTop: '16px', textAlign: 'center' }}>
                        <a 
                          href={`https://www.curseforge.com/minecraft/mc-addons/${selectedMod.slug}/files`}
                          target="_blank" 
                          rel="noopener noreferrer"
                          className="btn btn-secondary"
                        >
                          <ExternalLink size={16} />
                          <span>Ver todos los archivos en CurseForge</span>
                        </a>
                      </div>
                    )}
                  </div>

                  <div style={{ display: 'flex', flexDirection: 'column', gap: '16px' }}>
                    <div style={{ background: 'var(--color-surface)', borderRadius: '12px', padding: '16px', border: '1px solid var(--glass-border)' }}>
                      <h4 style={{ fontSize: '1rem', fontWeight: 600, marginBottom: '12px' }}>Información del addon</h4>
                      <div style={{ display: 'flex', flexDirection: 'column', gap: '8px', fontSize: '0.875rem' }}>
                        <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                          <span style={{ color: 'var(--text-muted)' }}>ID</span>
                          <span style={{ fontFamily: 'monospace' }}>{selectedMod.id}</span>
                        </div>
                        <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                          <span style={{ color: 'var(--text-muted)' }}>Slug</span>
                          <span>{selectedMod.slug}</span>
                        </div>
                        <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                          <span style={{ color: 'var(--text-muted)' }}>Estado</span>
                          <span className={selectedMod.is_available ? 'badge badge-success' : 'badge badge-danger'}>
                            {selectedMod.is_available ? 'Disponible' : 'No disponible'}
                          </span>
                        </div>
                        <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                          <span style={{ color: 'var(--text-muted)' }}>Destacado</span>
                          <span>{selectedMod.is_featured ? 'Sí' : 'No'}</span>
                        </div>
                      </div>
                    </div>

                    <div style={{ background: 'var(--color-surface)', borderRadius: '12px', padding: '16px', border: '1px solid var(--glass-border)' }}>
                      <h4 style={{ fontSize: '1rem', fontWeight: 600, marginBottom: '12px' }}>Enlaces</h4>
                      <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
                        {selectedMod.links.website_url && (
                          <a href={selectedMod.links.website_url} target="_blank" rel="noopener noreferrer" className="btn btn-secondary btn-sm" style={{ justifyContent: 'flex-start' }}>
                            <ExternalLink size={16} />
                            <span>Sitio web</span>
                          </a>
                        )}
                        {selectedMod.links.wiki_url && (
                          <a href={selectedMod.links.wiki_url} target="_blank" rel="noopener noreferrer" className="btn btn-secondary btn-sm" style={{ justifyContent: 'flex-start' }}>
                            <ExternalLink size={16} />
                            <span>Wiki</span>
                          </a>
                        )}
                        {selectedMod.links.issues_url && (
                          <a href={selectedMod.links.issues_url} target="_blank" rel="noopener noreferrer" className="btn btn-secondary btn-sm" style={{ justifyContent: 'flex-start' }}>
                            <ExternalLink size={16} />
                            <span>Issues</span>
                          </a>
                        )}
                        {selectedMod.links.source_url && (
                          <a href={selectedMod.links.source_url} target="_blank" rel="noopener noreferrer" className="btn btn-secondary btn-sm" style={{ justifyContent: 'flex-start' }}>
                            <ExternalLink size={16} />
                            <span>Código fuente</span>
                          </a>
                        )}
                        <a 
                          href={`https://www.curseforge.com/minecraft/mc-addons/${selectedMod.slug}`}
                          target="_blank" 
                          rel="noopener noreferrer"
                          className="btn btn-primary btn-sm" 
                          style={{ justifyContent: 'flex-start' }}
                        >
                          <ExternalLink size={16} />
                          <span>Ver en CurseForge</span>
                        </a>
                      </div>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}