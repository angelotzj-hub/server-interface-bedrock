import { useState } from 'react';
import { useAppStore } from '../store';
import { 
  Wifi, Server, Key, Unlock, 
  Play, Square, ExternalLink, Copy,
  AlertCircle, CheckCircle, Info, Settings, Save, RefreshCw
} from 'lucide-react';

export function PlayitPage() {
  const { playitStatus, startPlayit, stopPlayit, detectPlayit, getTunnelInfo, updatePlayitConfig } = useAppStore();
  const [playitPath, setPlayitPath] = useState('');
  const [detecting, setDetecting] = useState(false);
  const [tunnelInfo, setTunnelInfo] = useState<any>(null);
  const [showAuthInfo, setShowAuthInfo] = useState(false);

  const handleDetectPlayit = async () => {
    const config = useAppStore.getState().config;
    if (!config?.server.server_path) {
      alert('Primero configura la ruta del servidor en Configuración');
      return;
    }
    
    setDetecting(true);
    try {
      const result = await detectPlayit(config.server.server_path);
      if (result.found) {
        setPlayitPath(result.path);
        await updatePlayitConfig(result.path);
      }
      alert(result.found 
        ? `Playit encontrado en: ${result.path}\nAutenticado: ${result.is_authenticated ? 'Sí' : 'No'}`
        : 'No se encontró Playit en la carpeta del servidor.\nRuta esperada: tools/playit/playit.exe'
      );
    } catch (error) {
      console.error('Detection failed:', error);
      alert('Error al detectar Playit');
    } finally {
      setDetecting(false);
    }
  };

  const handleGetTunnelInfo = async () => {
    try {
      const info = await getTunnelInfo();
      setTunnelInfo(info);
    } catch (error) {
      console.error('Failed to get tunnel info:', error);
    }
  };

  const copyToClipboard = (text: string) => {
    navigator.clipboard.writeText(text);
    alert('Copiado al portapapeles');
  };

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '24px', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: '700', marginBottom: '4px' }}>Integración Playit.gg</h2>
          <p style={{ color: 'var(--text-secondary)' }}>Gestiona el túnel de Playit para acceso externo al servidor</p>
        </div>
        
        <div style={{ display: 'flex', gap: '12px' }}>
          <button className="btn btn-secondary" onClick={handleDetectPlayit} disabled={detecting}>
            <RefreshCw size={18} className={detecting ? 'animate-spin' : ''} />
            <span>Detectar Playit</span>
          </button>
          <button className="btn btn-primary" onClick={handleGetTunnelInfo}>
            <Wifi size={18} />
            <span>Info de Túnel</span>
          </button>
        </div>
      </div>

      {/* Status Cards */}
      <div className="stats-grid">
        <div className="stat-card">
          <div className="stat-icon cyan">
            <Wifi size={24} />
          </div>
          <div className="stat-content">
            <div className="stat-value">
              <span className={`badge ${playitStatus.is_running ? 'badge-running' : 'badge-stopped'}`} style={{ fontSize: '0.75rem' }}>
                {playitStatus.is_running ? 'Conectado' : 'Desconectado'}
              </span>
            </div>
            <div className="stat-label">Estado de Playit</div>
            {playitStatus.is_running && playitStatus.uptime && (
              <div className="stat-change positive">Uptime: {playitStatus.uptime}</div>
            )}
          </div>
        </div>

        <div className="stat-card">
          <div className="stat-icon purple">
            <Unlock size={24} />
          </div>
          <div className="stat-content">
            <div className="stat-value">
              <span className={`badge ${playitStatus.is_authenticated ? 'badge-running' : 'badge-warning'}`} style={{ fontSize: '0.75rem' }}>
                {playitStatus.is_authenticated ? 'Autenticado' : 'No autenticado'}
              </span>
            </div>
            <div className="stat-label">Autenticación</div>
          </div>
        </div>

        <div className="stat-card">
          <div className="stat-icon green">
            <Server size={24} />
          </div>
          <div className="stat-content">
            <div className="stat-value">
              {tunnelInfo?.address || playitStatus.tunnel_info?.address || 'N/A'}
            </div>
            <div className="stat-label">Dirección del Túnel</div>
            {tunnelInfo?.port && (
              <div className="stat-change">Puerto: {tunnelInfo.port} • Protocolo: {tunnelInfo.protocol}</div>
            )}
          </div>
        </div>

        <div className="stat-card">
          <div className="stat-icon orange">
            <Info size={24} />
          </div>
          <div className="stat-content">
            <div className="stat-value">{playitStatus.pid?.toString() || 'N/A'}</div>
            <div className="stat-label">PID del Proceso</div>
          </div>
        </div>
      </div>

      {/* Main Actions */}
      <div className="card" style={{ marginTop: '24px' }}>
        <div className="card-header">
          <h2 className="card-title">Control de Playit</h2>
        </div>
        <div className="card-content">
          <div className="actions-grid">
            <button
              className={`action-btn ${playitStatus.is_running ? '' : 'primary'}`}
              onClick={startPlayit}
              disabled={playitStatus.is_running || !playitPath}
            >
              <Play size={28} />
              <span>INICIAR PLAYIT</span>
            </button>
            <button
              className={`action-btn ${playitStatus.is_running ? 'primary' : ''}`}
              onClick={stopPlayit}
              disabled={!playitStatus.is_running}
            >
              <Square size={28} />
              <span>DETENER PLAYIT</span>
            </button>
            <button className="action-btn" onClick={handleDetectPlayit} disabled={detecting}>
              <RefreshCw size={28} />
              <span>DETECTAR PLAYIT</span>
            </button>
            <button className="action-btn" onClick={() => setShowAuthInfo(!showAuthInfo)}>
              <Settings size={28} />
              <span>INFO DE AUTENTICACIÓN</span>
            </button>
          </div>
        </div>
      </div>

      {/* Tunnel Info */}
      {(tunnelInfo || playitStatus.tunnel_info) && (
        <div className="card" style={{ marginTop: '24px' }}>
          <div className="card-header">
            <h2 className="card-title">Información del Túnel</h2>
            <div style={{ display: 'flex', gap: '8px' }}>
              <button className="btn btn-secondary btn-sm btn-icon" onClick={() => copyToClipboard(tunnelInfo?.address || playitStatus.tunnel_info?.address || '')} title="Copiar dirección">
                <Copy size={16} />
              </button>
              <button className="btn btn-secondary btn-sm btn-icon" onClick={() => window.open(`https://playit.gg`, '_blank')} title="Abrir Playit.gg">
                <ExternalLink size={16} />
              </button>
            </div>
          </div>
          <div className="card-content">
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(200px, 1fr))', gap: '16px' }}>
              <div>
                <div className="form-label">ID del Túnel</div>
                <div style={{ fontFamily: 'monospace', fontSize: '0.875rem', wordBreak: 'break-all' }}>
                  {tunnelInfo?.tunnel_id || playitStatus.tunnel_info?.tunnel_id || 'N/A'}
                </div>
              </div>
              <div>
                <div className="form-label">Puerto</div>
                <div style={{ fontWeight: 500 }}>{tunnelInfo?.port || playitStatus.tunnel_info?.port || 'N/A'}</div>
              </div>
              <div>
                <div className="form-label">Protocolo</div>
                <span className="badge badge-cyan">{tunnelInfo?.protocol || playitStatus.tunnel_info?.protocol || 'N/A'}</span>
              </div>
              <div>
                <div className="form-label">Dirección Completa</div>
                <div style={{ fontFamily: 'monospace', fontSize: '0.875rem', wordBreak: 'break-all' }}>
                  {tunnelInfo?.address || playitStatus.tunnel_info?.address || 'N/A'}
                </div>
              </div>
              <div>
                <div className="form-label">Estado</div>
                <span className={`badge ${tunnelInfo?.is_active || playitStatus.tunnel_info?.is_active ? 'badge-running' : 'badge-stopped'}`}>
                  {tunnelInfo?.is_active || playitStatus.tunnel_info?.is_active ? 'Activo' : 'Inactivo'}
                </span>
              </div>
            </div>
            
            <div style={{ marginTop: '24px', padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <h4 style={{ marginBottom: '12px', display: 'flex', alignItems: 'center', gap: '8px' }}>
                <Info size={18} style={{ color: 'var(--color-accent-cyan)' }} />
                Cómo conectarse
              </h4>
              <p style={{ color: 'var(--text-secondary)', marginBottom: '12px', fontSize: '0.875rem' }}>
                Los jugadores pueden conectarse usando la dirección del túnel mostrada arriba.
                El puerto y protocolo dependen de la configuración de tu túnel en Playit.gg.
              </p>
              <div style={{ display: 'flex', gap: '12px', flexWrap: 'wrap' }}>
                <code style={{ background: 'var(--color-primary)', padding: '8px 12px', borderRadius: '6px', fontSize: '0.875rem', border: '1px solid var(--glass-border)' }}>
                  {tunnelInfo?.address || playitStatus.tunnel_info?.address || 'tu-tunel.playit.gg:19132'}
                </code>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Authentication Info */}
      {showAuthInfo && (
        <div className="card" style={{ marginTop: '24px' }}>
          <div className="card-header">
            <h2 className="card-title">Información de Autenticación</h2>
          </div>
          <div className="card-content">
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(300px, 1fr))', gap: '24px' }}>
              <div>
                <h4 style={{ marginBottom: '16px', display: 'flex', alignItems: 'center', gap: '8px' }}>
                  <Key size={18} />
                  Cómo funciona la autenticación
                </h4>
                <ul style={{ color: 'var(--text-secondary)', fontSize: '0.875rem', lineHeight: 1.8, paddingLeft: '20px' }}>
                  <li>Playit.gg usa un sistema de <strong>claim codes</strong> (códigos de reclamación)</li>
                  <li>La primera vez, ejecuta <code>playit.exe</code> manualmente para autenticarte</li>
                  <li>Las credenciales se guardan en <code>%APPDATA%/playit</code> o en la carpeta del ejecutable</li>
                  <li>SERVER BEDROCK INTERFACE detecta y usa la autenticación existente <strong>sin modificarla</strong></li>
                  <li>No se crean nuevos túneles ni se cambian puertos/protocolos</li>
                </ul>
              </div>
              <div>
                <h4 style={{ marginBottom: '16px', display: 'flex', alignItems: 'center', gap: '8px' }}>
                  <AlertCircle size={18} style={{ color: 'var(--status-warning)' }} />
                  Requisitos
                </h4>
                <ul style={{ color: 'var(--text-secondary)', fontSize: '0.875rem', lineHeight: 1.8, paddingLeft: '20px' }}>
                  <li>Playit instalado en <code>tools/playit/playit.exe</code> dentro del servidor</li>
                  <li>Ejecutable <code>playit.exe</code> oficial de playit.gg</li>
                  <li>Autenticación previa completada (claim code usado)</li>
                  <li>Túnel configurado en la web de playit.gg</li>
                </ul>
              </div>
            </div>
            
            <div style={{ marginTop: '24px', padding: '16px', background: 'rgba(16, 185, 129, 0.1)', borderRadius: '8px', border: '1px solid rgba(16, 185, 129, 0.2)' }}>
              <h4 style={{ marginBottom: '12px', display: 'flex', alignItems: 'center', gap: '8px', color: 'var(--status-running)' }}>
                <CheckCircle size={18} />
                Primer uso - Pasos recomendados
              </h4>
              <ol style={{ color: 'var(--text-secondary)', fontSize: '0.875rem', lineHeight: 2, paddingLeft: '20px' }}>
                <li>Descarga <code>playit.exe</code> oficial de <a href="https://playit.gg/download" target="_blank" style={{ color: 'var(--color-accent-cyan)' }}>playit.gg/download</a></li>
                <li>Colócalo en <code>tools/playit/playit.exe</code> dentro de tu carpeta del servidor</li>
                <li>Ejecuta <code>playit.exe</code> manualmente desde CMD/PowerShell</li>
                <li>Sigue las instrucciones para autenticar (claim code)</li>
                <li>Configura tu túnel en la web de Playit.gg</li>
                <li>Vuelve a SERVER BEDROCK INTERFACE y usa "Detectar Playit"</li>
              </ol>
            </div>
          </div>
        </div>
      )}

      {/* Path Configuration */}
      <div className="card" style={{ marginTop: '24px' }}>
        <div className="card-header">
          <h2 className="card-title">Configuración de Ruta</h2>
        </div>
        <div className="card-content">
          <div className="form-group">
            <label className="form-label">Ruta del ejecutable Playit</label>
            <div style={{ display: 'flex', gap: '12px' }}>
              <input
                type="text"
                className="form-input"
                value={playitPath}
                onChange={(e) => setPlayitPath(e.target.value)}
                placeholder="C:\\ruta\\al\\servidor\\tools\\playit\\playit.exe"
                style={{ flex: 1 }}
              />
              <button className="btn btn-secondary" onClick={handleDetectPlayit} disabled={detecting}>
                <RefreshCw size={18} className={detecting ? 'animate-spin' : ''} />
                <span>Detectar</span>
              </button>
            </div>
          </div>
          <button className="btn btn-primary" onClick={() => updatePlayitConfig(playitPath)} disabled={!playitPath}>
            <Save size={18} />
            <span>Guardar Configuración</span>
          </button>
        </div>
      </div>
    </div>
  );
}