import { useState, useEffect } from 'react';
import { useAppStore } from '../store';
import {
  Wifi, Server, Play, Square, ExternalLink, Copy,
  AlertCircle, CheckCircle, RefreshCw, Save, Link2, ScrollText
} from 'lucide-react';

function Check({ ok, label }: { ok: boolean; label: string }) {
  return (
    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '6px 0' }}>
      <span style={{ fontSize: '0.875rem' }}>{label}</span>
      <span className={`badge ${ok ? 'badge-running' : 'badge-stopped'}`}>{ok ? 'Sí' : 'No'}</span>
    </div>
  );
}

export function PlayitPage() {
  const {
    config, playitStatus, startPlayit, stopPlayit, detectPlayit,
    updatePlayitConfig,
  } = useAppStore();
  const [playitPath, setPlayitPath] = useState('');
  const [detecting, setDetecting] = useState(false);
  const [saving, setSaving] = useState(false);
  const [showLog, setShowLog] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!playitPath) {
      setPlayitPath(config?.server.playit_path || '');
    }
  }, [config?.server.playit_path, playitPath]);

  const handleDetectPlayit = async () => {
    const serverPath = config?.server.server_path;
    if (!serverPath) {
      setError('Primero configura la ruta del servidor en Configuración');
      return;
    }

    setDetecting(true);
    setError(null);
    try {
      const result = await detectPlayit(serverPath);
      if (result.found) {
        setPlayitPath(result.path);
        await updatePlayitConfig(result.path);
      } else {
        setError('No se encontró ningún ejecutable de Playit en la carpeta del servidor.');
      }
    } catch (e) {
      setError(`Error al detectar Playit: ${e}`);
    } finally {
      setDetecting(false);
    }
  };

  const handleSavePath = async () => {
    setSaving(true);
    setError(null);
    try {
      await updatePlayitConfig(playitPath);
    } catch (e) {
      setError(`No se pudo guardar la ruta: ${e}`);
    } finally {
      setSaving(false);
    }
  };

  const handleStart = async () => {
    setError(null);
    try {
      await startPlayit();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleStop = async () => {
    setError(null);
    try {
      await stopPlayit();
    } catch (e) {
      setError(String(e));
    }
  };

  const copyToClipboard = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      setError('No se pudo copiar al portapapeles');
    }
  };

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '24px', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: '700', marginBottom: '4px' }}>Integración Playit.gg</h2>
          <p style={{ color: 'var(--text-secondary)' }}>Túnel para acceso externo al servidor</p>
        </div>
        <button className="btn btn-secondary" onClick={handleDetectPlayit} disabled={detecting}>
          <RefreshCw size={18} className={detecting ? 'animate-spin' : ''} />
          <span>Detectar Playit</span>
        </button>
      </div>

      {error && (
        <div style={{ marginBottom: '16px', padding: '12px 16px', borderRadius: '8px', background: 'rgba(239, 68, 68, 0.1)', border: '1px solid rgba(239, 68, 68, 0.3)', display: 'flex', gap: '8px' }}>
          <AlertCircle size={18} style={{ color: 'var(--status-stopped)', flexShrink: 0 }} />
          <span style={{ fontSize: '0.875rem' }}>{error}</span>
        </div>
      )}

      {/* Status Cards */}
      <div className="stats-grid">
        <div className="stat-card">
          <div className="stat-icon cyan"><Wifi size={24} /></div>
          <div className="stat-content">
            <div className="stat-value">
              <span className={`badge ${playitStatus.tunnel_connected ? 'badge-running' : playitStatus.process_started ? 'badge-warning' : 'badge-stopped'}`} style={{ fontSize: '0.75rem' }}>
                {playitStatus.tunnel_state}
              </span>
            </div>
            <div className="stat-label">Estado del túnel</div>
            {playitStatus.uptime && <div className="stat-change positive">Uptime: {playitStatus.uptime}</div>}
          </div>
        </div>

        <div className="stat-card">
          <div className="stat-icon green"><Server size={24} /></div>
          <div className="stat-content">
            <div className="stat-value" style={{ fontSize: '1rem', wordBreak: 'break-all' }}>
              {playitStatus.public_address || 'No disponible'}
            </div>
            <div className="stat-label">Dirección pública</div>
          </div>
        </div>

        <div className="stat-card">
          <div className="stat-icon purple"><Link2 size={24} /></div>
          <div className="stat-content">
            <div className="stat-value">{playitStatus.tunnel_count}</div>
            <div className="stat-label">Túneles cargados</div>
            {playitStatus.agent_id && (
              <div className="stat-change" style={{ fontFamily: 'monospace', fontSize: '0.65rem' }}>{playitStatus.agent_id}</div>
            )}
          </div>
        </div>

        <div className="stat-card">
          <div className="stat-icon orange"><Play size={24} /></div>
          <div className="stat-content">
            <div className="stat-value">{playitStatus.pid?.toString() || 'N/A'}</div>
            <div className="stat-label">PID del proceso</div>
          </div>
        </div>
      </div>

      {/* Estados reales, en orden */}
      <div className="card" style={{ marginTop: '24px' }}>
        <div className="card-header">
          <h2 className="card-title">Estados reales</h2>
        </div>
        <div className="card-content">
          <Check ok={playitStatus.executable_detected} label="1. Ejecutable detectado" />
          <Check ok={playitStatus.process_started} label="2. Proceso iniciado" />
          <Check ok={playitStatus.agent_linked} label="3. Agente vinculado a la cuenta" />
          <Check ok={playitStatus.tunnel_connected} label="4. Túnel conectado" />
          <p style={{ marginTop: '12px', fontSize: '0.75rem', color: 'var(--text-muted)' }}>
            El estado no se marca como conectado solo porque el archivo exista: se basa en los eventos
            reales que reporta el proceso de Playit.
          </p>
        </div>
      </div>

      {/* Claim link */}
      {playitStatus.claim_link && (
        <div className="card" style={{ marginTop: '24px', borderColor: 'var(--status-warning)' }}>
          <div className="card-header">
            <h2 className="card-title">Vinculación requerida</h2>
          </div>
          <div className="card-content">
            <p style={{ fontSize: '0.875rem', color: 'var(--text-secondary)', marginBottom: '12px' }}>
              Playit pide vincular este equipo a tu cuenta. Abre el enlace, inicia sesión y confirma.
            </p>
            <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
              <a className="btn btn-primary" href={playitStatus.claim_link} target="_blank" rel="noreferrer">
                <ExternalLink size={16} />
                <span>Abrir enlace</span>
              </a>
              <button className="btn btn-secondary" onClick={() => copyToClipboard(playitStatus.claim_link!)}>
                <Copy size={16} />
                <span>Copiar enlace</span>
              </button>
            </div>
            <code style={{ display: 'block', marginTop: '12px', fontSize: '0.75rem', wordBreak: 'break-all' }}>
              {playitStatus.claim_link}
            </code>
          </div>
        </div>
      )}

      {/* Public address */}
      {playitStatus.public_address && (
        <div className="card" style={{ marginTop: '24px' }}>
          <div className="card-header">
            <h2 className="card-title">Dirección para conectarse</h2>
            <button className="btn btn-secondary btn-sm" onClick={() => copyToClipboard(playitStatus.public_address!)}>
              <Copy size={16} />
              <span>Copiar</span>
            </button>
          </div>
          <div className="card-content">
            <code style={{ fontSize: '1rem', wordBreak: 'break-all' }}>{playitStatus.public_address}</code>
          </div>
        </div>
      )}

      {/* Main Actions */}
      <div className="card" style={{ marginTop: '24px' }}>
        <div className="card-header">
          <h2 className="card-title">Control de Playit</h2>
        </div>
        <div className="card-content">
          <div className="actions-grid">
            <button
              className={`action-btn ${playitStatus.process_started ? '' : 'primary'}`}
              onClick={handleStart}
              disabled={playitStatus.process_started || !playitStatus.executable_detected}
            >
              <Play size={28} />
              <span>INICIAR PLAYIT</span>
            </button>
            <button
              className={`action-btn ${playitStatus.process_started ? 'primary' : ''}`}
              onClick={handleStop}
              disabled={!playitStatus.process_started}
            >
              <Square size={28} />
              <span>DETENER PLAYIT</span>
            </button>
            <button className="action-btn" onClick={() => setShowLog(!showLog)}>
              <ScrollText size={28} />
              <span>{showLog ? 'OCULTAR LOG' : 'VER LOG'}</span>
            </button>
          </div>
          {!playitStatus.executable_detected && (
            <p style={{ marginTop: '12px', fontSize: '0.875rem', color: 'var(--status-warning)', display: 'flex', gap: '8px', alignItems: 'center' }}>
              <AlertCircle size={16} />
              Configura la ruta del ejecutable de Playit más abajo para poder iniciarlo.
            </p>
          )}
        </div>
      </div>

      {showLog && (
        <div className="card" style={{ marginTop: '24px' }}>
          <div className="card-header">
            <h2 className="card-title">Últimas líneas de Playit</h2>
          </div>
          <div className="card-content">
            {playitStatus.last_lines.length === 0 ? (
              <p style={{ fontSize: '0.875rem', color: 'var(--text-muted)' }}>Todavía no hay salida del proceso.</p>
            ) : (
              <pre style={{ maxHeight: '260px', overflow: 'auto', fontSize: '0.7rem', background: 'var(--color-primary)', padding: '8px', borderRadius: '6px', whiteSpace: 'pre-wrap', wordBreak: 'break-word' }}>
                {playitStatus.last_lines.join('\n')}
              </pre>
            )}
          </div>
        </div>
      )}

      {/* Path Configuration */}
      <div className="card" style={{ marginTop: '24px' }}>
        <div className="card-header">
          <h2 className="card-title">Ruta del ejecutable</h2>
        </div>
        <div className="card-content">
          <div className="form-group">
            <label className="form-label">Ejecutable de Playit (por ejemplo playit-windows-x86_64-signed.exe)</label>
            <div style={{ display: 'flex', gap: '12px', flexWrap: 'wrap' }}>
              <input
                type="text"
                className="form-input"
                value={playitPath}
                onChange={(e) => setPlayitPath(e.target.value)}
                placeholder="C:\ruta\al\servidor\playit.exe"
                style={{ flex: 1, minWidth: '240px' }}
              />
              <button className="btn btn-secondary" onClick={handleDetectPlayit} disabled={detecting}>
                <RefreshCw size={18} className={detecting ? 'animate-spin' : ''} />
                <span>Detectar</span>
              </button>
              <button className="btn btn-primary" onClick={handleSavePath} disabled={saving || !playitPath}>
                <Save size={18} />
                <span>Guardar</span>
              </button>
            </div>
          </div>
          <p style={{ fontSize: '0.75rem', color: 'var(--text-muted)', display: 'flex', gap: '6px', alignItems: 'center' }}>
            <CheckCircle size={14} />
            La ruta puede ser absoluta o estar junto al servidor. No se asume el nombre playit.exe.
          </p>
        </div>
      </div>
    </div>
  );
}
