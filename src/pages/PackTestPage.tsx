import { useState } from 'react';
import { useAppStore } from '../store';
import { 
  Play, RotateCcw, CheckCircle, Info, Package,
  X, Copy, FileJson, RefreshCw
} from 'lucide-react';

export function PackTestPage() {
  const { 
    addons, 
    createPackTestEnvironment, 
    cleanupPackTestEnvironment, 
    getPackTestStatus,
    addNotification
  } = useAppStore();
  
  const [selectedAddons, setSelectedAddons] = useState<string[]>([]);
  const [worldName, setWorldName] = useState('TestWorld');
  const [gameMode, setGameMode] = useState('survival');
  const [difficulty, setDifficulty] = useState('normal');
  const [maxPlayers, setMaxPlayers] = useState(10);
  const [creating, setCreating] = useState(false);
  const [testResult, setTestResult] = useState<any>(null);
  const [showInstructions, setShowInstructions] = useState(false);
  const [checkingStatus, setCheckingStatus] = useState(false);

  const availableAddons = addons.filter(a => !a.is_active);

  const toggleAddon = (addonId: string) => {
    setSelectedAddons(prev => 
      prev.includes(addonId) 
        ? prev.filter(id => id !== addonId)
        : [...prev, addonId]
    );
  };

  const handleCreateTest = async () => {
    if (selectedAddons.length === 0) {
      addNotification({
        type: 'warning',
        title: 'Sin addons seleccionados',
        message: 'Selecciona al menos un addon para probar',
      });
      return;
    }

    setCreating(true);
    try {
      const result = await createPackTestEnvironment({
        world_name: worldName,
        addon_ids: selectedAddons,
        game_mode: gameMode,
        difficulty: difficulty,
        max_players: maxPlayers,
      });
      
      setTestResult(result);
      setShowInstructions(true);
      
      addNotification({
        type: 'success',
        title: 'Entorno de prueba creado',
        message: `Listo en ${result.test_dir}`,
      });
    } catch (error) {
      console.error('Failed to create test environment:', error);
      addNotification({
        type: 'error',
        title: 'Error',
        message: 'No se pudo crear el entorno de prueba',
      });
    } finally {
      setCreating(false);
    }
  };

  const handleCleanup = async () => {
    try {
      await cleanupPackTestEnvironment();
      setTestResult(null);
      setShowInstructions(false);
      addNotification({
        type: 'info',
        title: 'Entorno limpiado',
        message: 'El entorno de prueba ha sido eliminado',
      });
    } catch (error) {
      console.error('Failed to cleanup test environment:', error);
      addNotification({
        type: 'error',
        title: 'Error',
        message: 'No se pudo limpiar el entorno de prueba',
      });
    }
  };

  const handleCheckStatus = async () => {
    setCheckingStatus(true);
    try {
      const status = await getPackTestStatus();
      if (status) {
        setTestResult(status);
        setShowInstructions(true);
      } else {
        setTestResult(null);
        setShowInstructions(false);
        addNotification({
          type: 'info',
          title: 'Sin entorno de prueba',
          message: 'No hay un entorno de prueba existente',
        });
      }
    } catch (error) {
      console.error('Failed to check test status:', error);
    } finally {
      setCheckingStatus(false);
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
          <h2 style={{ fontSize: '1.5rem', fontWeight: '700', marginBottom: '4px' }}>Entorno de Prueba de Packs</h2>
          <p style={{ color: 'var(--text-secondary)' }}>Crea un servidor de prueba aislado para validar tus addons antes de activarlos</p>
        </div>
      </div>

      {/* Status Card */}
      {testResult && (
        <div className="card" style={{ marginBottom: '24px', borderLeft: '4px solid var(--color-success)' }}>
          <div className="card-content" style={{ padding: '20px 24px' }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: '16px' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
                <CheckCircle size={24} style={{ color: 'var(--color-success)' }} />
                <div>
                  <div style={{ fontWeight: 600, fontSize: '1rem' }}>Entorno de prueba listo</div>
                  <div style={{ fontSize: '0.875rem', color: 'var(--text-secondary)', fontFamily: 'monospace' }}>
                    {testResult.test_dir}
                  </div>
                </div>
              </div>
              <div style={{ display: 'flex', gap: '8px' }}>
                <button 
                  className="btn btn-secondary btn-sm"
                  onClick={() => copyToClipboard(testResult.test_dir)}
                >
                  <Copy size={14} />
                  <span>Copiar ruta</span>
                </button>
                <button 
                  className="btn btn-secondary btn-sm"
                  onClick={() => setShowInstructions(!showInstructions)}
                >
                  <Info size={14} />
                  <span>{showInstructions ? 'Ocultar' : 'Ver'} instrucciones</span>
                </button>
                <button 
                  className="btn btn-danger btn-sm"
                  onClick={handleCleanup}
                >
                  <X size={14} />
                  <span>Limpiar</span>
                </button>
              </div>
            </div>

            {showInstructions && (
              <div style={{ marginTop: '20px', paddingTop: '20px', borderTop: '1px solid var(--glass-border)' }}>
                <h4 style={{ fontSize: '0.875rem', fontWeight: 600, marginBottom: '12px', color: 'var(--text-secondary)' }}>
                  Instrucciones para iniciar el servidor de prueba:
                </h4>
                <ol style={{ paddingLeft: '24px', lineHeight: 2, color: 'var(--text-secondary)', fontSize: '0.875rem' }}>
                  {testResult.instructions.map((instruction: string, i: number) => (
                    <li key={i}>
                      {instruction.startsWith('Addons incluidos:') ? (
                        <>
                          <strong>Addons incluidos: </strong>
                          <span style={{ fontFamily: 'monospace' }}>{instruction.replace('Addons incluidos: ', '')}</span>
                        </>
                      ) : (
                        instruction
                      )}
                    </li>
                  ))}
                </ol>
                <div style={{ marginTop: '16px', padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px' }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: '8px', marginBottom: '8px' }}>
                    <Info size={16} style={{ color: 'var(--color-primary)' }} />
                    <strong>Nota importante:</strong>
                  </div>
                  <ul style={{ paddingLeft: '24px', fontSize: '0.875rem', color: 'var(--text-secondary)', lineHeight: 1.8 }}>
                    <li>Este entorno es completamente independiente de tu servidor principal</li>
                    <li>Los cambios en el mundo de prueba no afectan a tu servidor real</li>
                    <li>Puerto por defecto: <code>19133</code> (diferente del puerto principal)</li>
                    <li>Modo online desactivado para permitir conexiones locales sin autenticación</li>
                    <li>Usa <code>localhost:19133</code> para conectar desde Minecraft Bedrock</li>
                  </ul>
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {!testResult && (
        <div className="card" style={{ marginBottom: '24px', borderLeft: '4px solid var(--color-info)' }}>
          <div className="card-content" style={{ padding: '20px 24px' }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: '16px' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
                <Info size={24} style={{ color: 'var(--color-info)' }} />
                <div>
                  <div style={{ fontWeight: 600, fontSize: '1rem' }}>No hay entorno de prueba activo</div>
                  <div style={{ fontSize: '0.875rem', color: 'var(--text-secondary)' }}>
                    Crea uno nuevo seleccionando addons y configurando las opciones abajo
                  </div>
                </div>
              </div>
              <button 
                className="btn btn-secondary"
                onClick={handleCheckStatus}
                disabled={checkingStatus}
              >
                <RefreshCw size={18} className={checkingStatus ? 'animate-spin' : ''} />
                <span>Verificar estado existente</span>
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Configuration */}
      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-header">
          <h3 className="card-title">Configuración del Entorno de Prueba</h3>
        </div>
        <div className="card-content" style={{ padding: '24px' }}>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(250px, 1fr))', gap: '20px' }}>
            <div className="form-group">
              <label className="form-label">Nombre del Mundo</label>
              <input
                type="text"
                className="form-input"
                value={worldName}
                onChange={(e) => setWorldName(e.target.value)}
                placeholder="TestWorld"
              />
            </div>

            <div className="form-group">
              <label className="form-label">Modo de Juego</label>
              <select className="form-select" value={gameMode} onChange={(e) => setGameMode(e.target.value)}>
                <option value="survival">Supervivencia</option>
                <option value="creative">Creativo</option>
                <option value="adventure">Aventura</option>
              </select>
            </div>

            <div className="form-group">
              <label className="form-label">Dificultad</label>
              <select className="form-select" value={difficulty} onChange={(e) => setDifficulty(e.target.value)}>
                <option value="peaceful">Pacífico</option>
                <option value="easy">Fácil</option>
                <option value="normal">Normal</option>
                <option value="hard">Difícil</option>
              </select>
            </div>

            <div className="form-group">
              <label className="form-label">Máximo de Jugadores</label>
              <input
                type="number"
                className="form-input"
                value={maxPlayers}
                onChange={(e) => setMaxPlayers(Math.max(1, Math.min(100, parseInt(e.target.value) || 10)))}
                min={1}
                max={100}
              />
            </div>
          </div>
        </div>
      </div>

      {/* Addon Selection */}
      <div className="card">
        <div className="card-header">
          <h3 className="card-title">Seleccionar Addons para Probar</h3>
          <div style={{ fontSize: '0.875rem', color: 'var(--text-muted)' }}>
            {selectedAddons.length} de {availableAddons.length} addons seleccionados
          </div>
        </div>
        <div className="card-content" style={{ padding: '24px' }}>
          {availableAddons.length === 0 ? (
            <div style={{ textAlign: 'center', padding: '48px 24px' }}>
              <Package size={48} className="empty-state-icon" style={{ color: 'var(--text-muted)' }} />
              <h4 className="empty-state-title" style={{ marginTop: '16px', marginBottom: '8px' }}>No hay addons disponibles</h4>
              <p className="empty-state-text" style={{ color: 'var(--text-secondary)' }}>
                Importa addons primero o activa/desactiva algunos para hacerlos disponibles para prueba
              </p>
            </div>
          ) : (
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(300px, 1fr))', gap: '12px' }}>
              {availableAddons.map(addon => (
                <label 
                  key={addon.id}
                  style={{ 
                    display: 'flex', 
                    alignItems: 'center', 
                    gap: '12px',
                    padding: '12px 16px',
                    border: `1px solid ${selectedAddons.includes(addon.id) ? 'var(--color-primary)' : 'var(--glass-border)'}`,
                    borderRadius: '8px',
                    background: selectedAddons.includes(addon.id) ? 'var(--color-primary-light)' : 'var(--glass-bg)',
                    cursor: 'pointer',
                    transition: 'all 0.2s ease'
                  }}
                >
                  <input
                    type="checkbox"
                    checked={selectedAddons.includes(addon.id)}
                    onChange={() => toggleAddon(addon.id)}
                    style={{ width: '18px', height: '18px', accentColor: 'var(--color-primary)' }}
                  />
                  <div className={`stat-icon ${addon.addon_type === 'behavior_pack' ? 'green' : addon.addon_type === 'resource_pack' ? 'cyan' : 'purple'}`} style={{ width: '32px', height: '32px', flexShrink: 0 }}>
                    {addon.addon_type === 'behavior_pack' && <Package size={16} />}
                    {addon.addon_type === 'resource_pack' && <FileJson size={16} />}
                    {addon.addon_type === 'both' && <> <Package size={16} /> <FileJson size={16} /> </>}
                  </div>
                  <div style={{ flex: 1, minWidth: 0 }}>
                    <div style={{ fontWeight: 500, whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                      {addon.name}
                    </div>
                    <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>
                      v{addon.version} • {addon.addon_type === 'behavior_pack' ? 'Behavior Pack' : addon.addon_type === 'resource_pack' ? 'Resource Pack' : 'BP + RP'}
                    </div>
                  </div>
                  <span className={`badge badge-${addon.addon_type === 'behavior_pack' ? 'success' : addon.addon_type === 'resource_pack' ? 'info' : 'purple'}`} style={{ fontSize: '0.625rem' }}>
                    {addon.addon_type === 'behavior_pack' ? 'BP' : addon.addon_type === 'resource_pack' ? 'RP' : 'BP+RP'}
                  </span>
                </label>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Create Button */}
      <div style={{ display: 'flex', justifyContent: 'center', marginTop: '24px' }}>
        <button 
          className="btn btn-primary"
          onClick={handleCreateTest}
          disabled={creating || selectedAddons.length === 0}
          style={{ padding: '16px 48px', fontSize: '1rem' }}
        >
          {creating ? (
            <>
              <RotateCcw size={20} className="animate-spin" />
              <span style={{ marginLeft: '8px' }}>Creando entorno...</span>
            </>
          ) : (
            <>
              <Play size={20} />
              <span style={{ marginLeft: '8px' }}>Crear Entorno de Prueba</span>
            </>
          )}
        </button>
      </div>
    </div>
  );
}