import { useState, useRef, useEffect, useMemo } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useAppStore } from '../store';
import type { ConsoleLog } from '../types';
import { 
  Trash2, Search, Terminal, Send, Loader2, Pause, Play, Download
} from 'lucide-react';
import { formatDate } from '../utils/helpers';

export function ConsolePage() {
  const { consoleLogs, sendCommand, clearConsoleLogs, searchConsoleLogs, getConsoleStats, addNotification } = useAppStore();
  const [logs, setLogs] = useState<typeof consoleLogs>([]);
  const [command, setCommand] = useState('');
  const [searchQuery, setSearchQuery] = useState('');
  const [playerFilter, setPlayerFilter] = useState('');
  const [levelFilter, setLevelFilter] = useState<'all' | 'info' | 'warn' | 'error' | 'debug' | 'command' | 'output'>('all');
  const [sourceFilter, setSourceFilter] = useState<'all' | 'server' | 'playit' | 'system'>('all');
  const [autoScroll, setAutoScroll] = useState(true);
  const [paused, setPaused] = useState(false);
  const [loading, setLoading] = useState(false);
  const [stats, setStats] = useState<any>(null);
  const logsEndRef = useRef<HTMLDivElement>(null);
  const commandHistory = useRef<string[]>([]);
  const [historyIndex, setHistoryIndex] = useState(-1);
  const inputRef = useRef<HTMLInputElement>(null);

  // Load initial logs
  useEffect(() => {
    loadLogs();
    loadStats();
  }, []);

  useEffect(() => {
    if (autoScroll) {
      logsEndRef.current?.scrollIntoView({ behavior: 'smooth' });
    }
  }, [logs, autoScroll]);

  useEffect(() => {
    // Subscribe to store logs
    if (!paused) setLogs(consoleLogs);
  }, [consoleLogs, paused]);

  const loadLogs = async () => {
    setLoading(true);
    try {
      const data = await invoke<ConsoleLog[]>('get_console_logs', { limit: 5000 });
      setLogs(data);
    } catch (error) {
      console.error('Failed to load logs:', error);
      addNotification({ type: 'error', title: 'No se pudieron cargar los logs', message: String(error) });
    } finally {
      setLoading(false);
    }
  };

  const loadStats = async () => {
    try {
      const data = await getConsoleStats();
      setStats(data);
    } catch (error) {
      console.error('Failed to load stats:', error);
    }
  };

  const handleSendCommand = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!command.trim()) return;

    try {
      const sent = await sendCommand(command);
      if (!sent) throw new Error('El servidor no aceptó el comando.');
      commandHistory.current.unshift(command);
      if (commandHistory.current.length > 50) commandHistory.current.pop();
      setCommand('');
      setHistoryIndex(-1);
    } catch (error) {
      console.error('Failed to send command:', error);
      addNotification({ type: 'error', title: 'No se pudo enviar el comando', message: String(error) });
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (historyIndex < commandHistory.current.length - 1) {
        setHistoryIndex(prev => prev + 1);
        setCommand(commandHistory.current[historyIndex + 1]);
      }
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (historyIndex > 0) {
        setHistoryIndex(prev => prev - 1);
        setCommand(commandHistory.current[historyIndex - 1]);
      } else if (historyIndex === 0) {
        setHistoryIndex(-1);
        setCommand('');
      }
    }
  };

  const handleClear = async () => {
    if (confirm('¿Limpiar la consola? Esta acción no se puede deshacer.')) {
      await clearConsoleLogs();
      setLogs([]);
      loadStats();
    }
  };

  const handleSearch = async () => {
    if (!searchQuery.trim()) {
      loadLogs();
      return;
    }
    setLoading(true);
    try {
      const data = await searchConsoleLogs(searchQuery, 5000);
      setLogs(data);
    } catch (error) {
      console.error('Search failed:', error);
      addNotification({ type: 'error', title: 'Falló la búsqueda de logs', message: String(error) });
    } finally {
      setLoading(false);
    }
  };

  const filteredLogs = useMemo(() => logs.filter(log => {
    const matchesLevel = levelFilter === 'all' || log.level === levelFilter;
    const matchesSource = sourceFilter === 'all' || log.source === sourceFilter;
    const needle = playerFilter.trim().toLocaleLowerCase();
    const matchesPlayer = !needle
      || `${log.message} ${log.raw_line || ''}`.toLocaleLowerCase().includes(needle);
    return matchesLevel && matchesSource && matchesPlayer;
  }), [levelFilter, logs, playerFilter, sourceFilter]);

  const exportSelection = () => {
    if (filteredLogs.length === 0) return;
    const content = filteredLogs
      .map(log => `${log.timestamp} [${log.level.toUpperCase()}] [${log.source}] ${log.message}`)
      .join('\r\n');
    const url = URL.createObjectURL(new Blob([content], { type: 'text/plain;charset=utf-8' }));
    const anchor = document.createElement('a');
    anchor.href = url;
    anchor.download = `server-bedrock-logs-${new Date().toISOString().replace(/[:.]/g, '-')}.txt`;
    anchor.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  const getLevelBadge = (level: string) => {
    const badges: Record<string, { label: string; class: string }> = {
      error: { label: 'ERROR', class: 'badge-stopped' },
      warn: { label: 'WARN', class: 'badge-warning' },
      info: { label: 'INFO', class: 'badge-info' },
      debug: { label: 'DEBUG', class: 'badge-purple' },
      command: { label: 'CMD', class: 'badge-cyan' },
      output: { label: 'OUT', class: 'badge-running' },
    };
    return badges[level] || { label: level.toUpperCase(), class: 'badge-info' };
  };

  const getSourceBadge = (source: string) => {
    const badges: Record<string, { label: string; class: string }> = {
      server: { label: 'SERVER', class: 'badge-cyan' },
      playit: { label: 'PLAYIT', class: 'badge-purple' },
      system: { label: 'SYSTEM', class: 'badge-info' },
    };
    return badges[source] || { label: source.toUpperCase(), class: 'badge-info' };
  };

  return (
    <div className="page" style={{ display: 'flex', flexDirection: 'column', height: 'calc(100vh - 160px)' }}>
      {/* Toolbar */}
      <div className="card" style={{ marginBottom: '16px' }}>
        <div className="card-content" style={{ padding: '12px 24px' }}>
          <div style={{ display: 'flex', gap: '12px', flexWrap: 'wrap', alignItems: 'center' }}>
            <div style={{ display: 'flex', gap: '8px' }}>
              <button className="btn btn-danger btn-sm" onClick={handleClear} disabled={loading}>
                <Trash2 size={16} />
                <span>Limpiar</span>
              </button>
              <button className="btn btn-secondary btn-sm" onClick={loadLogs} disabled={loading}>
                <Loader2 size={16} className={loading ? 'animate-spin' : ''} />
                <span>Recargar</span>
              </button>
              <button className="btn btn-secondary btn-sm" onClick={() => setPaused(value => !value)}>
                {paused ? <Play size={16} /> : <Pause size={16} />}
                <span>{paused ? 'Reanudar' : 'Pausar'}</span>
              </button>
              <button className="btn btn-secondary btn-sm" onClick={exportSelection} disabled={!filteredLogs.length}>
                <Download size={16} />
                <span>Exportar selección</span>
              </button>
            </div>
            
            <div style={{ display: 'flex', gap: '8px' }}>
              <select value={levelFilter} onChange={(e) => setLevelFilter(e.target.value as any)} className="form-select" style={{ minWidth: '120px' }}>
                <option value="all">Todos los niveles</option>
                <option value="error">Error</option>
                <option value="warn">Advertencia</option>
                <option value="info">Info</option>
                <option value="debug">Debug</option>
                <option value="command">Comando</option>
                <option value="output">Salida</option>
              </select>
              <select value={sourceFilter} onChange={(e) => setSourceFilter(e.target.value as any)} className="form-select" style={{ minWidth: '120px' }}>
                <option value="all">Todas las fuentes</option>
                <option value="server">Servidor</option>
                <option value="playit">Playit</option>
                <option value="system">Sistema</option>
              </select>
            </div>

            <div style={{ position: 'relative', flex: 1, minWidth: '250px', maxWidth: '400px' }}>
              <Search className="icon" style={{ position: 'absolute', left: '12px', top: '50%', transform: 'translateY(-50%)', color: 'var(--text-muted)' }} size={18} />
              <input
                type="text"
                placeholder="Buscar en logs..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                onKeyDown={(e) => e.key === 'Enter' && handleSearch()}
                className="form-input"
                style={{ paddingLeft: '44px' }}
              />
            </div>

            <button className="btn btn-secondary btn-sm" onClick={handleSearch} disabled={loading || !searchQuery.trim()}>
              <Search size={16} />
              <span>Buscar</span>
            </button>

            <input
              type="search"
              className="form-input"
              placeholder="Filtrar por jugador..."
              aria-label="Filtrar logs por jugador"
              value={playerFilter}
              onChange={(event) => setPlayerFilter(event.target.value)}
              style={{ width: 190 }}
            />

            <label style={{ display: 'flex', alignItems: 'center', gap: '8px', cursor: 'pointer', color: 'var(--text-secondary)', fontSize: '0.875rem' }}>
              <input
                type="checkbox"
                checked={autoScroll}
                onChange={(e) => setAutoScroll(e.target.checked)}
                style={{ accentColor: 'var(--color-accent-purple)' }}
              />
              Auto-scroll
            </label>
          </div>
        </div>
      </div>

      {/* Console Output */}
      <div className="console" style={{ flex: 1, display: 'flex', flexDirection: 'column' }}>
        <div className="console-output" style={{ flex: 1, overflow: 'auto' }}>
          {filteredLogs.length === 0 ? (
            <div className="empty-state" style={{ height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', alignItems: 'center' }}>
              <Terminal size={64} className="empty-state-icon" />
              <h3 className="empty-state-title">Consola vacía</h3>
              <p className="empty-state-text">
                {loading ? 'Cargando logs...' : 'Los logs del servidor aparecerán aquí.'}
              </p>
            </div>
          ) : (
            <div style={{ padding: '16px' }}>
              {filteredLogs.map((log, index) => (
                <div
                  key={`${log.id}-${index}`}
                  className={`console-line ${getLevelBadge(log.level).class.replace('badge-', '')} ${getSourceBadge(log.source).class.replace('badge-', '')}`}
                  style={{ 
                    fontFamily: 'JetBrains Mono, monospace',
                    fontSize: 'var(--console-font-size)',
                    lineHeight: 1.5,
                    padding: '2px 8px',
                    borderRadius: '4px',
                    marginBottom: '1px',
                  }}
                >
                  <span style={{ color: 'var(--text-muted)', marginRight: '12px', fontSize: '0.7rem' }}>
                    {formatDate(log.timestamp)}
                  </span>
                  <span className={`badge ${getLevelBadge(log.level).class}`} style={{ marginRight: '8px', fontSize: '0.6rem' }}>
                    {getLevelBadge(log.level).label}
                  </span>
                  <span className={`badge ${getSourceBadge(log.source).class}`} style={{ marginRight: '8px', fontSize: '0.6rem' }}>
                    {getSourceBadge(log.source).label}
                  </span>
                  <span style={{ 
                    color: log.level === 'error' ? 'var(--status-stopped)' :
                           log.level === 'warn' ? 'var(--status-warning)' :
                           log.level === 'command' ? 'var(--color-accent-cyan-light)' :
                           log.level === 'output' ? 'var(--text-primary)' :
                           'var(--text-secondary)',
                    whiteSpace: 'pre-wrap',
                    wordBreak: 'break-word',
                  }}>
                    {log.message}
                  </span>
                </div>
              ))}
              <div ref={logsEndRef} />
            </div>
          )}
        </div>

        {/* Command Input */}
        <div className="console-input-container">
          <form onSubmit={handleSendCommand} className="console-input-row">
            <span className="console-prompt">&gt;</span>
            <input
              ref={inputRef}
              type="text"
              className="console-input"
              value={command}
              onChange={(e) => setCommand(e.target.value)}
              onKeyDown={handleKeyDown}
              placeholder="Escribe un comando (ej: help, gamemode creative, kick player)..."
              disabled={loading}
              autoFocus
            />
            <button type="submit" className="btn btn-primary btn-sm" disabled={loading || !command.trim()}>
              <Send size={16} />
            </button>
          </form>
        </div>
      </div>

      {/* Stats Bar */}
      {stats && (
        <div style={{ display: 'flex', gap: '24px', padding: '12px 24px', fontSize: '0.75rem', color: 'var(--text-muted)', borderTop: '1px solid var(--glass-border)', background: 'var(--glass-bg)' }}>
          <span>Total: <strong>{stats.total_logs}</strong></span>
          <span>Errores: <strong style={{ color: 'var(--status-stopped)' }}>{stats.error_count}</strong></span>
          <span>Advertencias: <strong style={{ color: 'var(--status-warning)' }}>{stats.warning_count}</strong></span>
          <span>Comandos: <strong style={{ color: 'var(--color-accent-cyan-light)' }}>{stats.command_count}</strong></span>
          <span>Server: <strong style={{ color: 'var(--color-accent-cyan-light)' }}>{stats.server_logs}</strong></span>
          <span>Playit: <strong style={{ color: 'var(--color-accent-purple-light)' }}>{stats.playit_logs}</strong></span>
          <span>Sistema: <strong style={{ color: 'var(--text-muted)' }}>{stats.system_logs}</strong></span>
        </div>
      )}
    </div>
  );
}