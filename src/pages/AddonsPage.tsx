import { useEffect, useMemo, useState } from 'react';
import { convertFileSrc } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { useAppStore } from '../store';
import type { AddonInfo, ActivePacksInfo, InstalledAddon, TrashEntry } from '../types';
import {
  Trash2, Package, Upload, Search, RefreshCw, RotateCcw,
  AlertTriangle, CheckCircle, XCircle, Box, FileJson,
  ArrowUp, ArrowDown, Layers, ArrowLeftRight,
} from 'lucide-react';
import { getAddonTypeLabel, getAddonTypeColor } from '../utils/helpers';

type Candidate = {
  path: string;
  incoming: AddonInfo;
  existing?: InstalledAddon;
};

type Report = {
  title: string;
  messages: string[];
  level: 'success' | 'warning' | 'error';
};

export function AddonsPage() {
  const {
    installedAddons, listInstalledAddons, importAddonFiles, analyzeAddon,
    uninstallAddon, setAddonActive, selectAddonFiles, listAddonTrash,
    restoreAddonTrash, setAddonInternal, getActivePacks, moveActivePack,
  } = useAppStore();

  const [searchQuery, setSearchQuery] = useState('');
  const [typeFilter, setTypeFilter] = useState<'all' | 'behavior_pack' | 'resource_pack' | 'both'>('all');
  const [tab, setTab] = useState<'externos' | 'internos'>('externos');
  const [activePacks, setActivePacksState] = useState<ActivePacksInfo | null>(null);
  const [dragging, setDragging] = useState(false);
  const [busy, setBusy] = useState(false);
  const [candidates, setCandidates] = useState<Candidate[] | null>(null);
  const [report, setReport] = useState<Report | null>(null);
  const [showTrash, setShowTrash] = useState(false);
  const [trash, setTrash] = useState<TrashEntry[]>([]);

  const refresh = async () => {
    try {
      await listInstalledAddons();
      try {
        setActivePacksState(await getActivePacks());
      } catch {
        setActivePacksState(null);
      }
    } catch (e) {
      setReport({ title: 'No se pudo leer la carpeta del servidor', messages: [String(e)], level: 'error' });
    }
  };

  useEffect(() => {
    refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const installPaths = async (paths: string[]) => {
    if (paths.length === 0) return;
    setBusy(true);
    const messages: string[] = [];
    let ok = 0;
    let failed = 0;
    let warned = 0;
    try {
      const results = await importAddonFiles(paths);
      for (const result of results) {
        if (result.success) {
          ok += 1;
          const name = result.addon?.name || 'Pack';
          messages.push(`✓ ${name}${result.addon?.version ? ` ${result.addon.version}` : ''}`);
          for (const warning of result.warnings || []) {
            warned += 1;
            messages.push(`⚠ ${warning}`);
          }
        } else {
          failed += 1;
          messages.push(`✗ ${result.error || 'Error al instalar'}`);
        }
      }
    } catch (e) {
      failed += 1;
      messages.push(`✗ ${String(e)}`);
    }
    await refresh();
    setBusy(false);
    setReport({
      title: `Instalación: ${ok} correcto(s), ${failed} fallo(s)${warned ? `, ${warned} aviso(s)` : ''}`,
      messages,
      level: failed > 0 ? (ok > 0 ? 'warning' : 'error') : (warned > 0 ? 'warning' : 'success'),
    });
  };

  const preparePaths = async (paths: string[]) => {
    if (paths.length === 0) return;
    setBusy(true);
    const analyzed: Candidate[] = [];
    const errors: string[] = [];

    for (const path of paths) {
      try {
        const result = await analyzeAddon(path);
        if (result?.success && result.addon) {
          const existing = installedAddons.find((a) => a.uuid === result.addon.uuid);
          analyzed.push({ path, incoming: result.addon, existing });
        } else {
          errors.push(`✗ ${path.split(/[\\/]/).pop()}: ${result?.error || 'archivo no válido'}`);
        }
      } catch (e) {
        errors.push(`✗ ${path.split(/[\\/]/).pop()}: ${String(e)}`);
      }
    }

    setBusy(false);

    if (analyzed.length === 0) {
      setReport({ title: 'No se pudo leer ningún addon', messages: errors, level: 'error' });
      return;
    }

    const updates = analyzed.filter((c) => c.existing);
    if (updates.length > 0) {
      setCandidates(analyzed);
      if (errors.length > 0) {
        setReport({ title: 'Algunos archivos no son válidos', messages: errors, level: 'warning' });
      }
      return;
    }

    if (errors.length > 0) {
      setReport({ title: 'Algunos archivos no son válidos', messages: errors, level: 'warning' });
    }
    await installPaths(analyzed.map((c) => c.path));
  };

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === 'over') {
          setDragging(true);
        } else if (payload.type === 'leave') {
          setDragging(false);
        } else if (payload.type === 'drop') {
          setDragging(false);
          preparePaths(payload.paths).catch((e) => setReport({
            title: 'Error al importar', messages: [String(e)], level: 'error',
          }));
        }
      })
      .then((fn) => { unlisten = fn; })
      .catch(() => undefined);
    return () => { if (unlisten) unlisten(); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [installedAddons]);

  const filtered = useMemo(() => installedAddons.filter((addon) => {
    const q = searchQuery.toLowerCase();
    const matchesSearch = addon.name.toLowerCase().includes(q)
      || addon.uuid.toLowerCase().includes(q)
      || addon.folder_name.toLowerCase().includes(q);
    const matchesType = typeFilter === 'all'
      || addon.addon_type === typeFilter
      || (typeFilter === 'behavior_pack' && addon.addon_type === 'both')
      || (typeFilter === 'resource_pack' && addon.addon_type === 'both');
    const matchesTab = tab === 'internos' ? addon.internal : !addon.internal;
    return matchesSearch && matchesType && matchesTab;
  }), [installedAddons, searchQuery, typeFilter, tab]);

  const internalCount = useMemo(
    () => installedAddons.filter((addon) => addon.internal).length,
    [installedAddons],
  );
  const externalCount = installedAddons.length - internalCount;

  const openTrash = async () => {
    setBusy(true);
    try {
      setTrash(await listAddonTrash());
      setShowTrash(true);
    } catch (e) {
      setReport({ title: 'No se pudo abrir la papelera', messages: [String(e)], level: 'error' });
    } finally {
      setBusy(false);
    }
  };

  const handleUninstall = async (addon: InstalledAddon) => {
    const label = addon.name || addon.folder_name || addon.uuid;
    if (!window.confirm(`¿Desinstalar "${label}"?\n\nSe moverá a la papelera de la app y se desactivará en todos los mundos. El mundo se respalda antes.`)) {
      return;
    }
    setBusy(true);
    try {
      await uninstallAddon(addon.uuid || addon.folder_path, true);
      await refresh();
      setReport({
        title: 'Addon desinstalado',
        messages: [`"${label}" se movió a la papelera. Puedes restaurarlo desde el botón Papelera.`],
        level: 'success',
      });
    } catch (e) {
      setReport({ title: 'No se pudo desinstalar', messages: [String(e)], level: 'error' });
    } finally {
      setBusy(false);
    }
  };

  const handleToggle = async (addon: InstalledAddon, active: boolean) => {
    if (addon.broken || !addon.uuid) return;
    setBusy(true);
    try {
      await setAddonActive(addon.uuid, addon.addon_type, active);
      await refresh();
      setReport({
        title: active ? 'Addon activado' : 'Addon desactivado',
        messages: [`${addon.name} en el mundo actual. Reinicia el servidor para aplicar el cambio.`],
        level: 'success',
      });
    } catch (e) {
      setReport({ title: 'No se pudo cambiar el estado', messages: [String(e)], level: 'error' });
    } finally {
      setBusy(false);
    }
  };

  const handleMoveTab = async (addon: InstalledAddon) => {
    const targetInternal = !addon.internal;
    setBusy(true);
    try {
      await setAddonInternal(addon.uuid, addon.folder_name, targetInternal);
      await refresh();
      setTab(targetInternal ? 'internos' : 'externos');
      setReport({
        title: targetInternal ? 'Movido a Internos' : 'Movido a Externos',
        messages: [
          `"${addon.name || addon.folder_name}" ahora aparece en la pestaña ${targetInternal ? 'Internos' : 'Externos'}. La decisión queda guardada.`,
        ],
        level: 'success',
      });
    } catch (e) {
      setReport({ title: 'No se pudo mover el pack', messages: [String(e)], level: 'error' });
    } finally {
      setBusy(false);
    }
  };

  const handlePriority = async (kind: 'behavior' | 'resource', uuid: string, delta: number) => {
    setBusy(true);
    try {
      const result = await moveActivePack(kind, uuid, delta);
      setActivePacksState({
        world: result.world,
        behavior: result.behavior,
        resource: result.resource,
      });
      setReport({
        title: 'Orden de prioridad guardado',
        messages: [
          `Se reescribio el orden en el mundo "${result.world}" y se guardo una copia del JSON en:\n${result.backup_path}`,
          'Reinicia el servidor para aplicar el nuevo orden.',
        ],
        level: 'warning',
      });
    } catch (e) {
      setReport({ title: 'No se pudo cambiar la prioridad', messages: [String(e)], level: 'error' });
    } finally {
      setBusy(false);
    }
  };

  const handleRestore = async (entry: TrashEntry) => {
    setBusy(true);
    try {
      await restoreAddonTrash(entry.path);
      const updated = await listAddonTrash();
      setTrash(updated);
      await refresh();
      setReport({
        title: 'Addon restaurado',
        messages: [`"${entry.name}" volvió a ${entry.original_path}. Actívalo de nuevo en el mundo si lo necesitas.`],
        level: 'success',
      });
    } catch (e) {
      setReport({ title: 'No se pudo restaurar', messages: [String(e)], level: 'error' });
    } finally {
      setBusy(false);
    }
  };

  const updates = candidates?.filter((c) => c.existing) || [];
  const newOnes = candidates?.filter((c) => !c.existing) || [];

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '24px', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: '700', marginBottom: '4px' }}>Gestión de Addons</h2>
          <p style={{ color: 'var(--text-secondary)' }}>
            Packs instalados en <code>behavior_packs</code>, <code>resource_packs</code> y carpetas <code>development_*</code>
          </p>
        </div>

        <div style={{ display: 'flex', gap: '12px', flexWrap: 'wrap' }}>
          <button className="btn btn-secondary" disabled={busy} onClick={openTrash}>
            <RotateCcw size={18} />
            <span>Papelera</span>
          </button>
          <button className="btn btn-secondary" disabled={busy} onClick={refresh}>
            <RefreshCw size={18} className={busy ? 'animate-spin' : ''} />
            <span>Escanear</span>
          </button>
          <button
            className="btn btn-primary"
            disabled={busy}
            onClick={async () => {
              const paths = await selectAddonFiles();
              await preparePaths(paths);
            }}
          >
            <Upload size={18} />
            <span>Instalar addons</span>
          </button>
        </div>
      </div>

      <div style={{ display: 'flex', gap: '8px', marginBottom: '16px', flexWrap: 'wrap' }}>
        <button
          className={tab === 'externos' ? 'btn btn-primary' : 'btn btn-secondary'}
          disabled={busy}
          onClick={() => setTab('externos')}
        >
          <Layers size={16} />
          <span>Externos ({externalCount})</span>
        </button>
        <button
          className={tab === 'internos' ? 'btn btn-primary' : 'btn btn-secondary'}
          disabled={busy}
          onClick={() => setTab('internos')}
        >
          <Box size={16} />
          <span>Internos ({internalCount})</span>
        </button>
      </div>

      <div
        className={`drop-zone ${dragging ? 'active' : ''}`}
        style={{ marginBottom: '24px', padding: '28px' }}
        onDragOver={(e) => { e.preventDefault(); setDragging(true); }}
        onDragLeave={() => setDragging(false)}
        onDrop={(e) => { e.preventDefault(); setDragging(false); }}
      >
        <Package className="drop-zone-icon" size={32} />
        <div className="drop-zone-title">
          {dragging ? 'Suelta los addons aquí' : 'Arrastra .mcaddon, .mcpack o .zip'}
        </div>
        <div className="drop-zone-text">
          Uno o varios archivos. Un .mcaddon puede contener behavior pack y resource pack a la vez.
        </div>
      </div>

      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-content" style={{ padding: '16px 24px' }}>
          <div style={{ display: 'flex', gap: '16px', flexWrap: 'wrap', alignItems: 'center' }}>
            <div style={{ position: 'relative', flex: 1, minWidth: '250px' }}>
              <Search className="icon" style={{ position: 'absolute', left: '12px', top: '50%', transform: 'translateY(-50%)', color: 'var(--text-muted)' }} size={18} />
              <input
                type="text"
                className="form-input"
                placeholder="Buscar por nombre, UUID o carpeta..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                style={{ paddingLeft: '40px' }}
              />
            </div>
            <select
              className="form-select"
              value={typeFilter}
              onChange={(e) => setTypeFilter(e.target.value as typeof typeFilter)}
              style={{ width: '220px' }}
            >
              <option value="all">Todos los tipos</option>
              <option value="behavior_pack">Behavior Packs</option>
              <option value="resource_pack">Resource Packs</option>
              <option value="both">Behavior + Resource</option>
            </select>
            <span className="badge badge-info">{filtered.length} pack(s)</span>
          </div>
        </div>
      </div>

      {filtered.length === 0 ? (
        <div className="empty-state">
          <Package className="empty-state-icon" size={48} />
          <h3 className="empty-state-title">
            {tab === 'internos' ? 'No hay packs internos' : 'No hay addons externos'}
          </h3>
          <p className="empty-state-text">
            Arrastra un .mcaddon/.mcpack/.zip o usa “Instalar addons”. También se muestran los packs que ya estaban en la carpeta del servidor.
          </p>
        </div>
      ) : (
        <div className="table-container">
          <table className="table">
            <thead>
              <tr>
                <th>Pack</th>
                <th>Tipo</th>
                <th>Versión</th>
                <th>Mundos donde está activo</th>
                <th>Estado</th>
                <th style={{ width: '190px' }}>Acciones</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((addon) => {
                const key = addon.folder_path || addon.uuid || addon.folder_name;
                const hasProblems = !addon.internal
                  && (addon.broken || addon.duplicate_uuid || addon.warnings.length > 0);
                return (
                  <tr key={key}>
                    <td>
                      <div style={{ display: 'flex', gap: '12px', alignItems: 'flex-start' }}>
                        <div className="stat-icon purple" style={{ width: '42px', height: '42px', flexShrink: 0, overflow: 'hidden' }}>
                          {addon.icon_path ? (
                            <img
                              src={convertFileSrc(addon.icon_path)}
                              alt=""
                              style={{ width: '100%', height: '100%', objectFit: 'cover' }}
                              onError={(e) => { (e.target as HTMLImageElement).style.display = 'none'; }}
                            />
                          ) : addon.addon_type === 'resource_pack' ? (
                            <FileJson size={18} />
                          ) : (
                            <Box size={18} />
                          )}
                        </div>
                        <div style={{ minWidth: 0 }}>
                          <div style={{ fontWeight: 600, display: 'flex', alignItems: 'center', gap: '6px' }}>
                            {addon.name || addon.folder_name}
                            {hasProblems && <AlertTriangle size={14} color="var(--warning, #f59e0b)" />}
                          </div>
                          <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)', wordBreak: 'break-all' }}>
                            {addon.uuid || 'sin UUID'}
                          </div>
                          <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>
                            {addon.folder_name}
                          </div>
                          {!addon.internal && addon.broken && (
                            <div style={{ fontSize: '0.75rem', color: 'var(--danger, #ef4444)' }}>
                              {addon.problem || 'Pack dañado'}
                            </div>
                          )}
                          {!addon.internal && addon.duplicate_uuid && (
                            <div style={{ fontSize: '0.75rem', color: 'var(--warning, #f59e0b)' }}>
                              UUID duplicado en otra carpeta
                            </div>
                          )}
                          {!addon.internal && addon.warnings.map((w, i) => (
                            <div key={i} style={{ fontSize: '0.75rem', color: 'var(--warning, #f59e0b)' }}>⚠ {w}</div>
                          ))}
                        </div>
                      </div>
                    </td>
                    <td>
                      <span className={`badge badge-${getAddonTypeColor(addon.addon_type)}`}>
                        {getAddonTypeLabel(addon.addon_type)}
                      </span>
                    </td>
                    <td>{addon.version || '—'}</td>
                    <td style={{ fontSize: '0.85rem' }}>
                      {addon.active_worlds.length > 0 ? addon.active_worlds.join(', ') : '—'}
                      {addon.active_in_current && (
                        <div><span className="badge badge-running">Activo en el mundo actual</span></div>
                      )}
                    </td>
                    <td>
                      {addon.broken ? (
                        <span className="badge badge-warning">Roto</span>
                      ) : addon.active_in_current ? (
                        <span className="badge badge-running">Activo</span>
                      ) : (
                        <span className="badge badge-stopped">Inactivo</span>
                      )}
                    </td>
                    <td>
                      <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
                        <button
                          className={addon.active_in_current ? 'btn btn-secondary btn-sm' : 'btn btn-success btn-sm'}
                          disabled={busy || addon.broken}
                          onClick={() => handleToggle(addon, !addon.active_in_current)}
                        >
                          {addon.active_in_current ? 'Desactivar' : 'Activar'}
                        </button>
                        <button
                          className="btn btn-secondary btn-sm"
                          disabled={busy}
                          onClick={() => handleMoveTab(addon)}
                          title="Guardar este pack en la otra pestana"
                        >
                          <ArrowLeftRight size={14} />
                          <span>{addon.internal ? 'A externos' : 'A internos'}</span>
                        </button>
                        {!addon.internal && (
                          <button
                            className="btn btn-danger btn-sm"
                            disabled={busy}
                            onClick={() => handleUninstall(addon)}
                            title="Mover a la papelera (se puede restaurar)"
                          >
                            <Trash2 size={14} />
                          </button>
                        )}
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {activePacks && (activePacks.behavior.length > 0 || activePacks.resource.length > 0) && (
        <div style={{ marginTop: '24px' }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: '12px', flexWrap: 'wrap', marginBottom: '12px' }}>
            <div>
              <h3 style={{ fontSize: '1.1rem', fontWeight: 700, marginBottom: '4px' }}>
                Prioridad de packs del mundo activo
              </h3>
              <p style={{ color: 'var(--text-secondary)', fontSize: '0.9rem', maxWidth: '760px' }}>
                Mundo: <strong>{activePacks.world}</strong>. Arriba = mayor prioridad. Bedrock carga los packs
                de abajo hacia arriba, asi que el primero de la lista se aplica al final y gana cuando dos
                packs modifican lo mismo.
              </p>
            </div>
            <span className="badge badge-warning">Requiere reiniciar el servidor</span>
          </div>

          <div style={{ display: 'flex', gap: '16px', flexWrap: 'wrap' }}>
            {(['behavior', 'resource'] as const).map((kind) => {
              const packs = activePacks[kind];
              const title = kind === 'behavior' ? 'Behavior Packs' : 'Resource Packs';
              return (
                <div key={kind} className="card" style={{ flex: 1, minWidth: '340px' }}>
                  <div className="card-header" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                    <h3 className="card-title" style={{ margin: 0 }}>{title}</h3>
                    <span className="badge badge-info">{packs.length}</span>
                  </div>
                  <div className="card-content" style={{ padding: '8px 16px' }}>
                    {packs.length === 0 ? (
                      <p style={{ color: 'var(--text-secondary)', fontSize: '0.9rem', padding: '8px 0' }}>
                        No hay packs activos de este tipo en el mundo.
                      </p>
                    ) : packs.map((pack) => (
                      <div
                        key={`${pack.uuid}-${pack.position}`}
                        style={{
                          display: 'flex', alignItems: 'center', gap: '8px',
                          padding: '8px 0', borderBottom: '1px solid var(--border)',
                        }}
                      >
                        <span className="badge badge-stopped" style={{ minWidth: '26px', justifyContent: 'center' }}>
                          {pack.position + 1}
                        </span>
                        <div style={{ flex: 1, minWidth: 0 }}>
                          <div style={{ fontWeight: 600, overflow: 'hidden', textOverflow: 'ellipsis' }}>
                            {pack.name}
                          </div>
                          <div style={{ fontSize: '0.72rem', color: 'var(--text-muted)', wordBreak: 'break-all' }}>
                            {pack.uuid}
                          </div>
                        </div>
                        <span className={`badge ${pack.internal ? 'badge-info' : 'badge-warning'}`}>
                          {pack.internal ? 'Interno' : 'Externo'}
                        </span>
                        <button
                          className="btn btn-secondary btn-sm"
                          disabled={busy || pack.position === 0}
                          onClick={() => handlePriority(kind, pack.uuid, -1)}
                          title="Subir prioridad"
                        >
                          <ArrowUp size={14} />
                        </button>
                        <button
                          className="btn btn-secondary btn-sm"
                          disabled={busy || pack.position === packs.length - 1}
                          onClick={() => handlePriority(kind, pack.uuid, 1)}
                          title="Bajar prioridad"
                        >
                          <ArrowDown size={14} />
                        </button>
                      </div>
                    ))}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {candidates && (
        <div className="modal-overlay">
          <div className="modal" style={{ maxWidth: '620px' }}>
            <div className="modal-header">
              <h3 className="modal-title">Ya existe un pack con ese UUID</h3>
              <button className="modal-close" onClick={() => setCandidates(null)}>×</button>
            </div>
            <div className="modal-body">
              {updates.map((c) => (
                <div key={c.path} style={{ padding: '10px 0', borderBottom: '1px solid var(--border)' }}>
                  <div style={{ fontWeight: 600 }}>{c.incoming.name}</div>
                  <div style={{ fontSize: '0.85rem', color: 'var(--text-secondary)', wordBreak: 'break-all' }}>
                    {c.incoming.uuid}
                  </div>
                  <div style={{ marginTop: '4px' }}>
                    Versión actual: <strong>{c.existing?.version || 'desconocida'}</strong>
                    {' → '}
                    nueva: <strong>{c.incoming.version}</strong>
                  </div>
                  <div style={{ fontSize: '0.8rem', color: 'var(--text-muted)' }}>
                    Carpeta: {c.existing?.folder_name}
                  </div>
                </div>
              ))}
              {newOnes.length > 0 && (
                <div style={{ marginTop: '12px', fontSize: '0.9rem' }}>
                  También se instalarán {newOnes.length} pack(s) nuevo(s): {newOnes.map((c) => c.incoming.name).join(', ')}.
                </div>
              )}
              <p style={{ marginTop: '12px', fontSize: '0.85rem', color: 'var(--text-secondary)' }}>
                Antes de cambiar se respalda el mundo y los JSON de activación. El servidor debe reiniciarse después.
              </p>
            </div>
            <div className="modal-footer">
              <button className="btn btn-secondary" onClick={() => setCandidates(null)}>Cancelar</button>
              <button
                className="btn btn-primary"
                disabled={busy}
                onClick={async () => {
                  const paths = candidates.map((c) => c.path);
                  setCandidates(null);
                  await installPaths(paths);
                }}
              >
                Actualizar / Instalar
              </button>
            </div>
          </div>
        </div>
      )}

      {report && (
        <div className="modal-overlay">
          <div className="modal" style={{ maxWidth: '640px' }}>
            <div className="modal-header">
              <h3 className="modal-title" style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                {report.level === 'success' && <CheckCircle size={20} color="var(--success, #22c55e)" />}
                {report.level === 'warning' && <AlertTriangle size={20} color="var(--warning, #f59e0b)" />}
                {report.level === 'error' && <XCircle size={20} color="var(--danger, #ef4444)" />}
                {report.title}
              </h3>
              <button className="modal-close" onClick={() => setReport(null)}>×</button>
            </div>
            <div className="modal-body" style={{ maxHeight: '45vh', overflowY: 'auto' }}>
              {report.messages.length === 0 ? (
                <p style={{ color: 'var(--text-secondary)' }}>Sin detalles.</p>
              ) : report.messages.map((m, i) => (
                <div key={i} style={{ padding: '4px 0', fontSize: '0.9rem', wordBreak: 'break-word' }}>{m}</div>
              ))}
            </div>
            <div className="modal-footer">
              <button className="btn btn-primary" onClick={() => setReport(null)}>Cerrar</button>
            </div>
          </div>
        </div>
      )}

      {showTrash && (
        <div className="modal-overlay">
          <div className="modal" style={{ maxWidth: '720px' }}>
            <div className="modal-header">
              <h3 className="modal-title">Papelera de addons</h3>
              <button className="modal-close" onClick={() => setShowTrash(false)}>×</button>
            </div>
            <div className="modal-body" style={{ maxHeight: '55vh', overflowY: 'auto' }}>
              {trash.length === 0 ? (
                <p style={{ color: 'var(--text-secondary)' }}>La papelera está vacía.</p>
              ) : trash.map((entry) => (
                <div key={entry.path} style={{ display: 'flex', justifyContent: 'space-between', gap: '12px', alignItems: 'center', padding: '10px 0', borderBottom: '1px solid var(--border)' }}>
                  <div style={{ minWidth: 0 }}>
                    <div style={{ fontWeight: 600 }}>{entry.name}</div>
                    <div style={{ fontSize: '0.8rem', color: 'var(--text-muted)', wordBreak: 'break-all' }}>{entry.original_path}</div>
                    <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>Eliminado: {entry.deleted_at}</div>
                  </div>
                  <button className="btn btn-secondary btn-sm" disabled={busy} onClick={() => handleRestore(entry)}>
                    Restaurar
                  </button>
                </div>
              ))}
            </div>
            <div className="modal-footer">
              <button className="btn btn-secondary" onClick={() => setShowTrash(false)}>Cerrar</button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
