import { useState } from 'react';
import { useAppStore } from '../store';
import { 
  Users, UserMinus, Ban, Shield, Crown, Wifi,
  Search, MoreVertical, X
} from 'lucide-react';
import { formatDate, formatDuration } from '../utils/helpers';

export function PlayersPage() {
  const { players, serverStatus } = useAppStore();
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedPlayer, setSelectedPlayer] = useState<string | null>(null);
  const [showDetails, setShowDetails] = useState(false);

  const filteredPlayers = players.filter(player => 
    player.name.toLowerCase().includes(searchQuery.toLowerCase())
  );

  // Demo players for development
  const demoPlayers = [
    { name: 'Steve', uuid: '123e4567-e89b-12d3-a456-426614174000', xuid: '2535412345678901234', platform: 'Windows 10', connected_at: new Date(Date.now() - 3600000).toISOString(), ping: 45 },
    { name: 'Alex', uuid: '123e4567-e89b-12d3-a456-426614174001', xuid: '2535412345678901235', platform: 'iOS', connected_at: new Date(Date.now() - 1800000).toISOString(), ping: 120 },
    { name: 'Herobrine', uuid: '123e4567-e89b-12d3-a456-426614174002', xuid: '2535412345678901236', platform: 'Android', connected_at: new Date(Date.now() - 300000).toISOString(), ping: 89 },
  ];

  const displayPlayers = filteredPlayers.length > 0 ? filteredPlayers : 
    (serverStatus.is_running ? demoPlayers : []);

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '24px', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: '700', marginBottom: '4px' }}>Jugadores Conectados</h2>
          <p style={{ color: 'var(--text-secondary)' }}>
            {serverStatus.is_running 
              ? `${displayPlayers.length} de ${serverStatus.max_players} jugadores en línea`
              : 'El servidor está detenido'
            }
          </p>
        </div>
        
        <div style={{ display: 'flex', gap: '12px' }}>
          <span className={`badge ${serverStatus.is_running ? 'badge-running' : 'badge-stopped'}`} style={{ fontSize: '0.75rem' }}>
            {serverStatus.is_running ? 'Servidor Activo' : 'Servidor Detenido'}
          </span>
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
                placeholder="Buscar jugadores por nombre..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                className="form-input"
                style={{ paddingLeft: '44px' }}
              />
            </div>
            <span style={{ color: 'var(--text-muted)', fontSize: '0.875rem' }}>
              {displayPlayers.length} jugador{displayPlayers.length !== 1 ? 'es' : ''} encontrado{displayPlayers.length !== 1 ? 's' : ''}
            </span>
          </div>
        </div>
      </div>

      {/* Players Table */}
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
              {displayPlayers.length === 0 ? (
                <tr>
                  <td colSpan={7} style={{ textAlign: 'center', padding: '48px' }}>
                    <div className="empty-state">
                      <Users size={64} className="empty-state-icon" />
                      <h3 className="empty-state-title">No hay jugadores conectados</h3>
                      <p className="empty-state-text">
                        {serverStatus.is_running 
                          ? 'Los jugadores aparecerán aquí cuando se conecten al servidor.'
                          : 'Inicia el servidor para permitir conexiones de jugadores.'
                        }
                      </p>
                    </div>
                  </td>
                </tr>
              ) : (
                displayPlayers.map((player, index) => {
                  const playerKey = player.uuid || String(index);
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
                            {player.ping ? `${player.ping}ms` : 'N/A'}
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
                          <button className="btn btn-warning btn-sm btn-icon" title="Expulsar" disabled>
                            <UserMinus size={16} />
                          </button>
                          <button className="btn btn-danger btn-sm btn-icon" title="Banear" disabled>
                            <Ban size={16} />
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

      {/* Player Details Modal */}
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
                const player = displayPlayers.find((p, i) => (p.uuid || String(i)) === selectedPlayer);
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
                        <div>{player.ping ? `${player.ping}ms` : 'N/A'}</div>
                      </div>
                      <div>
                        <div className="form-label">Conectado desde</div>
                        <div>{player.connected_at ? formatDate(player.connected_at) : 'N/A'}</div>
                      </div>
                      <div style={{ gridColumn: '1 / -1' }}>
                        <div className="form-label">Tiempo conectado</div>
                        <div>{player.connected_at ? formatDuration(Math.floor((Date.now() - new Date(player.connected_at).getTime()) / 1000)) : 'N/A'}</div>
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

      {/* Admin Tools Info */}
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
                  <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>Gestionar quién puede unirse</div>
                </div>
              </div>
              <button className="btn btn-secondary btn-sm" disabled style={{ width: '100%' }}>
                Próximamente
              </button>
            </div>
            <div style={{ padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '12px', marginBottom: '8px' }}>
                <div className="stat-icon orange"><Ban size={20} /></div>
                <div>
                  <div style={{ fontWeight: 600 }}>Lista de Baneos</div>
                  <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>Jugadores baneados del servidor</div>
                </div>
              </div>
              <button className="btn btn-secondary btn-sm" disabled style={{ width: '100%' }}>
                Próximamente
              </button>
            </div>
            <div style={{ padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '12px', marginBottom: '8px' }}>
                <div className="stat-icon cyan"><Crown size={20} /></div>
                <div>
                  <div style={{ fontWeight: 600 }}>Operadores (OPs)</div>
                  <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>Jugadores con permisos de admin</div>
                </div>
              </div>
              <button className="btn btn-secondary btn-sm" disabled style={{ width: '100%' }}>
                Próximamente
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}