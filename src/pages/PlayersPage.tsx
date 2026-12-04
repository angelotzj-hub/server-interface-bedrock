import { useState, useEffect } from 'react';
import { useAppStore } from '../store';
import {
  Users, UserMinus, Ban, Shield, Crown, Wifi,
  Search, MoreVertical, X, RefreshCw
} from 'lucide-react';
import { formatDate, formatDuration } from '../utils/helpers';

export function PlayersPage() {
  const {
    players, serverStatus, refreshPlayers,
    kickPlayer, opPlayer, deopPlayer,
    blocklistAdd, blocklistRemove, blocklistList,
  } = useAppStore();
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedPlayer, setSelectedPlayer] = useState<string | null>(null);
  const [showDetails, setShowDetails] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [blockedPlayers, setBlockedPlayers] = useState<string[]>([]);

  useEffect(() => {
    if (serverStatus.is_running) {
      refreshPlayers();
    }
  }, [serverStatus.is_running, refreshPlayers]);

  const handleRefresh = async () => {
    setRefreshing(true);
    await refreshPlayers();
    setRefreshing(false);
  };

  const handleKick = async (name: string) => {
    if (!window.confirm('\u00bfExpulsar a "' + name + '" del servidor?')) return;
    try {
      await kickPlayer(name);
      await refreshPlayers();
    } catch (e) {
      alert('No se pudo expulsar: ' + e);
    }
  };

  const handleOp = async (name: string) => {
    try {
      await opPlayer(name);
      alert(name + ' ahora es operador. Reinicia el servidor para aplicar permisos.');
    } catch (e) {
      alert('No se pudo hacer operador: ' + e);
    }
  };

  const handleDeop = async (name: string) => {
    try {
      await deopPlayer(name);
      alert(name + ' ya no es operador.');
    } catch (e) {
      alert('No se pudo quitar operador: ' + e);
    }
  };

  const handleBlockAdd = async (name: string) => {
    try {
      await blocklistAdd(name);
      setBlockedPlayers(await blocklistList());
      await refreshPlayers();
    } catch (e) {
      alert('No se pudo bloquear: ' + e);
    }
  };

  const handleBlockRemove = async (name: string) => {
    if (!window.confirm('\u00bfDesbloquear a "' + name + '"?')) return;
    try {
      await blocklistRemove(name);
      setBlockedPlayers(await blocklistList());
    } catch (e) {
      alert('No se pudo desbloquear: ' + e);
    }
  };

  const loadBlocked = async () => {
    try {
      setBlockedPlayers(await blocklistList());
    } catch {
      setBlockedPlayers([]);
    }
  };

  useEffect(() => {
    loadBlocked();
  }, []);

  const filteredPlayers = players.filter(player =>
    player.name.toLowerCase().includes(searchQuery.toLowerCase())
  );

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '24px', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: '700', marginBottom: '4px' }}>Jugadores Conectados</h2>
          <p style={{ color: 'var(--text-secondary)' }}>
            {serverStatus.is_running
              ? players.length + ' de ' + serverStatus.max_players + ' jugadores en línea'
              : 'El servidor está detenido'}
          </p>
        </div>
        <div style={{ display: 'flex', gap: '12px' }}>
          <span className={`badge ${serverStatus.is_running ? 'badge-running' : 'badge-stopped'}`} style={{ fontSize: '0.75rem' }}>
            {serverStatus.is_running ? 'Servidor Activo' : 'Servidor Detenido'}
          </span>
          <button className="btn btn-secondary btn-sm" onClick={handleRefresh} disabled={refreshing || !serverStatus.is_running}>
            <RefreshCw size={16} className={refreshing ? 'animate-spin' : ''} />
            <span>Actualizar</span>
          </button>
        </div>
      </div>

      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-content" style={{ padding: '16px 24px' }}>
          <div style={{ display: 'flex', gap: '16px', flexWrap: 'wrap', alignItems: 'center' }}>
            <div style={{ position: 'relative', flex: 1, minWidth: '250px' }}>
              <Search className="icon" style={{ position: 'absolute', left: '12px', top: '50%', transform: 'translateY(-50%)', color: 'var(--text-muted)' }} size={18} />
              <input
                type="text"
                placeholder="Buscar jugadores por nombre..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                className="form-input"
                style={{ paddingLeft: '44px' }}
              />
            </div>
            <span style={{ color: 'var(--text-muted)', fontSize: '0.875rem' }}>
              {filteredPlayers.length} jugador{filteredPlayers.length !== 1 ? 'es' : ''} encontrado{filteredPlayers.length !== 1 ? 's' : ''}
            </span>
          </div>
        </div>
      </div>

      <div className="card">
        <div className="table-container">
          <table className="table">
            <thead>
              <tr>
                <th style={{ width: '40px' }}></th>
                <th>Jugador</th>
                <th>Plataforma</th>
                <th>Ping</th>
                <th>Tiempo Conectado</th>
                <th>XUID</th>
                <th style={{ width: '120px' }}>Acciones</th>
              </tr>
            </thead>
            <tbody>
              {filteredPlayers.length === 0 ? (
                <tr>
                  <td colSpan={7} style={{ textAlign: 'center', padding: '48px' }}>
                    <div className="empty-state">
                      <Users size={64} className="empty-state-icon" />
                      <h3 className="empty-state-title">No hay jugadores conectados</h3>
                      <p className="empty-state-text">
                        {serverStatus.is_running
                          ? 'Los jugadores aparecerán aquí cuando se conecten al servidor.'
                          : 'Inicia el servidor para permitir conexiones de jugadores.'}
                      </p>
                    </div>
                  </td>
                </tr>
              ) : (
                filteredPlayers.map((player, index) => {
                  const playerKey = player.uuid || String(index);
                  const isBlocked = blockedPlayers.includes(player.name);
                  return (
                    <tr key={playerKey} style={{ opacity: selectedPlayer && selectedPlayer !== playerKey ? 0.5 : 1 }}>
                      <td>
                        <input
                          type="checkbox"
                          checked={selectedPlayer === playerKey}
                          onChange={(e) => setSelectedPlayer(e.target.checked ? playerKey : null)}
                          onClick={(e) => e.stopPropagation()}
                        />
                      </td>
                      <td>
                        <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
                          <div className="stat-icon purple" style={{ width: '32px', height: '32px' }}>
                            <Users size={16} />
                          </div>
                          <div>
                            <div style={{ fontWeight: 500 }}>{player.name}</div>
                            <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)', fontFamily: 'monospace' }}>
                              {player.uuid ? player.uuid.substring(0, 8) + '...' : 'N/A'}
                            </div>
                            {isBlocked && <div style={{ fontSize: '0.7rem', color: 'var(--status-stopped)', fontWeight: 500 }}>Bloqueado</div>}
                          </div>
                        </div>
                      </td>
                      <td>
                        <span className="badge badge-cyan">{player.platform || 'Desconocida'}</span>
                      </td>
                      <td>
                        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                          <Wifi size={14} style={{ color: player.ping && player.ping < 100 ? 'var(--status-running)' : player.ping && player.ping < 200 ? 'var(--status-warning)' : 'var(--status-stopped)' }} />
                          <span style={{ fontFamily: 'monospace', fontSize: '0.875rem' }}>
                            {player.ping ? player.ping + 'ms' : 'N/A'}
                          </span>
                        </div>
                      </td>
                      <td>
                        {player.connected_at && (
                          <span style={{ fontFamily: 'monospace', fontSize: '0.875rem' }}>
                            {formatDuration(Math.floor((Date.now() - new Date(player.connected_at).getTime()) / 1000))}
                          </span>
                        )}
                      </td>
                      <td style={{ fontFamily: 'monospace', fontSize: '0.75rem', color: 'var(--text-secondary)' }}>
                        {player.xuid ? player.xuid.substring(0, 12) + '...' : 'N/A'}
                      </td>
                      <td>
                        <div style={{ display: 'flex', gap: '4px' }}>
                          <button className="btn btn-secondary btn-sm btn-icon" title="Ver perfil" onClick={(e) => { e.stopPropagation(); setSelectedPlayer(playerKey); setShowDetails(true); }}>
                            <MoreVertical size={16} />
                          </button>
                          <button className="btn btn-warning btn-sm btn-icon" title="Expulsar" onClick={() => handleKick(player.name)}>
                            <UserMinus size={16} />
                          </button>
                          <button className="btn btn-secondary btn-sm btn-icon" title={isBlocked ? 'Desbloquear' : 'Bloquear'} onClick={() => isBlocked ? handleBlockRemove(player.name) : handleBlockAdd(player.name)}>
                            {isBlocked ? <Ban size={16} style={{ color: 'var(--text-secondary)' }} /> : <Shield size={16} style={{ color: 'var(--status-warning)' }} />}
                          </button>
                          <button className="btn btn-secondary btn-sm btn-icon" title="Operador" onClick={() => handleOp(player.name)}>
                            <Crown size={16} />
                          </button>
                          <button className="btn btn-secondary btn-sm btn-icon" title="Quitar Operador" onClick={() => handleDeop(player.name)}>
                            <Crown size={16} style={{ opacity: 0.5 }} />
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>

      {blockedPlayers.length > 0 && (
        <div className="card" style={{ marginTop: '24px', borderColor: 'var(--status-warning)' }}>
          <div className="card-header">
            <h2 className="card-title">Jugadores Bloqueados (' + blockedPlayers.length + ')</h2>
          </div>
          <div className="card-content">
            <p style={{ fontSize: '0.875rem', color: 'var(--text-secondary)', marginBottom: '12px' }}>
              Los jugadores en esta lista son expulsados automáticamente al conectar. Bedrock no tiene comando de ban nativo, así que la app gestiona este bloqueo internamente.
            </p>
            <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
              {blockedPlayers.map(name => (
                <span key={name} style={{ display: 'flex', alignItems: 'center', gap: '6px', background: 'rgba(239, 68, 68, 0.1)', padding: '4px 10px', borderRadius: '20px', border: '1px solid rgba(239, 68, 68, 0.2)' }}>
                  <span style={{ fontSize: '0.75rem', color: 'var(--status-stopped)' }}>{name}</span>
                  <button className="btn btn-secondary btn-sm" style={{ padding: '2px 6px' }} onClick={() => handleBlockRemove(name)}>
                    <X size={12} />
                  </button>
                </span>
              ))}
            </div>
          </div>
        </div>
      )}

      {showDetails && selectedPlayer && (
        <div className="modal-overlay" onClick={() => { setShowDetails(false); setSelectedPlayer(null); }}>
          <div className="modal" style={{ maxWidth: '600px' }} onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <h3 className="modal-title">Detalles del Jugador</h3>
              <button className="modal-close" onClick={() => { setShowDetails(false); setSelectedPlayer(null); }}>
                <X size={20} />
              </button>
            </div>
            <div className="modal-body">
              {(() => {
                const player = filteredPlayers.find((p, i) => (p.uuid || String(i)) === selectedPlayer);
                if (!player) return null;
                return (
                  <div>
                    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: '16px' }}>
                      <div>
                        <div className="form-label">Nombre</div>
                        <div style={{ fontWeight: 500 }}>{player.name}</div>
                      </div>
                      <div>
                        <div className="form-label">Plataforma</div>
                        <span className="badge badge-cyan">{player.platform || 'Desconocida'}</span>
                      </div>
                      <div>
                        <div className="form-label">UUID</div>
                        <div style={{ fontFamily: 'monospace', fontSize: '0.75rem', wordBreak: 'break-all' }}>{player.uuid || 'N/A'}</div>
                      </div>
                      <div>
                        <div className="form-label">XUID</div>
                        <div style={{ fontFamily: 'monospace', fontSize: '0.75rem', wordBreak: 'break-all' }}>{player.xuid || 'N/A'}</div>
                      </div>
                      <div>
                        <div className="form-label">Ping</div>
                        <div>{player.ping ? player.ping + 'ms' : 'N/A'}</div>
                      </div>
                      <div>
                        <div className="form-label">Conectado desde</div>
                        <div>{player.connected_at ? formatDate(player.connected_at) : 'N/A'}</div>
                      </div>
                      <div style={{ gridColumn: '1 / -1' }}>
                        <div className="form-label">Tiempo conectado</div>
                        <div>{player.connected_at ? formatDuration(Math.floor((Date.now() - new Date(player.connected_at).getTime()) / 1000)) : 'N/A'}</div>
                      </div>
                      <div style={{ gridColumn: '1 / -1' }}>
                        <div className="form-label">Estado de bloqueo</div>
                        <span className={`badge ${blockedPlayers.includes(player.name) ? 'badge-stopped' : 'badge-running'}`}>
                          {blockedPlayers.includes(player.name) ? 'Bloqueado' : 'No bloqueado'}
                        </span>
                      </div>
                    </div>
                  </div>
                );
              })()}
            </div>
            <div className="modal-footer">
              <button className="btn btn-secondary" onClick={() => { setShowDetails(false); setSelectedPlayer(null); }}>Cerrar</button>
            </div>
          </div>
        </div>
      )}

      <div className="card" style={{ marginTop: '24px' }}>
        <div className="card-header">
          <h2 className="card-title">Herramientas de Administración</h2>
        </div>
        <div className="card-content">
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(250px, 1fr))', gap: '16px' }}>
            <div style={{ padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '12px', marginBottom: '8px' }}>
                <div className="stat-icon purple"><Shield size={20} /></div>
                <div>
                  <div style={{ fontWeight: 600 }}>Lista de Permisos (allowlist)</div>
                  <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>Gestionar quién puede unirse al servidor</div>
                </div>
              </div>
            </div>
            <div style={{ padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '12px', marginBottom: '8px' }}>
                <div className="stat-icon orange"><Ban size={20} /></div>
                <div>
                  <div style={{ fontWeight: 600 }}>Lista de Bloqueo (sin ban nativo)</div>
                  <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>Jugadores bloqueados por la app (Bedrock no tiene comando ban)</div>
                </div>
              </div>
            </div>
            <div style={{ padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '12px', marginBottom: '8px' }}>
                <div className="stat-icon cyan"><Crown size={20} /></div>
                <div>
                  <div style={{ fontWeight: 600 }}>Operadores (OPs)</div>
                  <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>Jugadores con permisos de admin (op / deop)</div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}