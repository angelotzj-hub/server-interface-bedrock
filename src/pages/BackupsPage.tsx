import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useAppStore } from '../store';
import type { BackupInfo, BackupVerificationResult } from '../types';
import {
  Database, Trash2, RotateCcw,
  Search, CheckCircle,
  X, HardDrive, FolderOpen, Eye,
  FileText, Save
} from 'lucide-react';
import { formatBytes, formatDate, getBackupTypeLabel, getBackupStatusLabel } from '../utils/helpers';

export function BackupsPage() {
  const {
    backups, restoreWorldBackup, deleteBackup, verifyBackup, refreshBackups,
    scanWorlds, createFullBackup, selectBackupFile, selectDirectory, serverStatus,
    addNotification,
  } = useAppStore();
  const [searchQuery, setSearchQuery] = useState('');
  const [typeFilter, setTypeFilter] = useState<'all' | 'world' | 'addons' | 'full' | 'config'>('all');
  const [statusFilter, setStatusFilter] = useState<'all' | 'completed' | 'in_progress' | 'failed' | 'incomplete'>('all');
  const [selectedBackup, setSelectedBackup] = useState<string | null>(null);
  const [showDetails, setShowDetails] = useState(false);
  const [creatingBackup, setCreatingBackup] = useState(false);
  const [verifyingBackup, setVerifyingBackup] = useState<string | null>(null);
  const [verificationResult, setVerificationResult] = useState<BackupVerificationResult | null>(null);
  const [restoringBackup, setRestoringBackup] = useState<string | null>(null);
  const [importingBackup, setImportingBackup] = useState(false);
  const [selectingBackupDest, setSelectingBackupDest] = useState(false);
  const [backupDestination, setBackupDestination] = useState('');
  const [retentionCount, setRetentionCount] = useState(20);
  const [maxTotalGb, setMaxTotalGb] = useState(5);
  const [savingPolicy, setSavingPolicy] = useState(false);
  const [rotationCandidateCount, setRotationCandidateCount] = useState(0);

  useEffect(() => {
    void loadBackupPolicy();
  }, []);

  const loadBackupPolicy = async () => {
    try {
      const policy = await invoke<{ destination: string; retention_count: number; max_total_bytes: number }>('get_backup_policy');
      setBackupDestination(policy.destination);
      setRetentionCount(policy.retention_count);
      setMaxTotalGb(policy.max_total_bytes === 0 ? 0 : policy.max_total_bytes / 1024 ** 3);
    } catch (error) {
      addNotification({ type: 'error', title: 'No se pudo cargar la política de backups', message: String(error) });
    }
  };

  const saveBackupPolicy = async (destination = backupDestination) => {
    setSavingPolicy(true);
    try {
      const policy = await invoke<{ destination: string; retention_count: number; max_total_bytes: number }>(
        'set_backup_policy',
        {
          destination,
          retentionCount,
          maxTotalBytes: maxTotalGb === 0 ? 0 : Math.round(maxTotalGb * 1024 ** 3),
        },
      );
      setBackupDestination(policy.destination);
      addNotification({ type: 'success', title: 'Política guardada', message: 'Rotación y destino de backups actualizados.' });
    } catch (error) {
      addNotification({ type: 'error', title: 'No se pudo guardar la política', message: String(error) });
    } finally {
      setSavingPolicy(false);
    }
  };

  const reviewRotation = async () => {
    try {
      const plan = await invoke<{
        total_count: number;
        total_bytes: number;
        retention_count: number;
        max_total_bytes: number;
        candidates: BackupInfo[];
      }>('get_backup_rotation_plan');
      setRotationCandidateCount(plan.candidates.length);
      if (plan.candidates.length === 0) {
        alert('La rotación está dentro de los límites. No hay backups antiguos que retirar.');
        return;
      }
      const candidates = plan.candidates.map((item) => `• ${item.name} (${formatBytes(item.size_bytes)})`).join('\n');
      const confirmed = window.confirm(
        `El almacenamiento actual es ${formatBytes(plan.total_bytes)} en ${plan.total_count} backups. ` +
        `La política conserva ${plan.retention_count} y limita el total a ${plan.max_total_bytes === 0 ? 'sin límite' : formatBytes(plan.max_total_bytes)}.\n\n` +
        `Se propone borrar:\n${candidates}\n\n¿Retirar estos backups antiguos?`
      );
      if (!confirmed) return;
      const removed = await invoke<number>('apply_backup_rotation', {
        backupIds: plan.candidates.map((item) => item.id),
      });
      await refreshBackups();
      setRotationCandidateCount(0);
      addNotification({ type: 'success', title: 'Rotación completada', message: `Se retiraron ${removed} backups confirmados.` });
    } catch (error) {
      addNotification({ type: 'error', title: 'No se pudo aplicar la rotación', message: String(error) });
    }
  };

  const filteredBackups = backups.filter(backup => {
    const matchesSearch = backup.name.toLowerCase().includes(searchQuery.toLowerCase());
    const matchesType = typeFilter === 'all' || backup.backup_type === typeFilter;
    const matchesStatus = statusFilter === 'all' || backup.status === statusFilter;
    return matchesSearch && matchesType && matchesStatus;
  });

  const handleCreateFullBackup = async () => {
    if (!confirm('¿Crear una copia de seguridad completa del servidor? Esto puede tardar varios minutos.')) return;
    
    setCreatingBackup(true);
    try {
      await createFullBackup();
      await refreshBackups();
      await reviewRotation();
    } catch (error) {
      addNotification({ type: 'error', title: 'Falló el backup completo', message: String(error) });
    } finally {
      setCreatingBackup(false);
    }
  };

  const handleSelectBackupFile = async () => {
    setImportingBackup(true);
    try {
      const path = await selectBackupFile();
      if (path) {
        console.log('Backup file selected:', path);
      }
    } catch (error) {
      console.error('Failed to select backup file:', error);
    } finally {
      setImportingBackup(false);
    }
  };

  const handleSelectBackupDestination = async () => {
    setSelectingBackupDest(true);
    try {
      const path = await selectDirectory();
      if (path) {
        await saveBackupPolicy(path);
      }
    } catch (error) {
      console.error('Failed to select backup destination:', error);
    } finally {
      setSelectingBackupDest(false);
    }
  };

  const handleVerify = async (backupId: string) => {
    setVerifyingBackup(backupId);
    setVerificationResult(null);
    try {
      const result = await verifyBackup(backupId);
      setVerificationResult(result);
    } catch (error) {
      alert(`No se pudo verificar el backup: ${error}`);
    } finally {
      setVerifyingBackup(null);
    }
  };

  const handleRestore = async (backup: BackupInfo) => {
    setRestoringBackup(backup.id);
    setVerificationResult(null);
    try {
      const verification = await verifyBackup(backup.id);
      setVerificationResult(verification);
      setSelectedBackup(backup.id);
      setShowDetails(true);
      if (!verification.is_complete) {
        alert(`No se restaurará "${backup.name}": la validación de integridad falló.\n${verification.errors.join('\n')}`);
        return;
      }

      const confirmed = window.confirm(
        `La integridad se validó (${verification.file_count} archivos, ZIP ${formatBytes(verification.size_bytes)}, contenido ${formatBytes(verification.uncompressed_size_bytes)}). ` +
        `La restauración creará primero un backup del mundo actual. Si el servidor está activo, se detendrá y quedará detenido. ` +
        `¿Restaurar "${backup.name}"?`
      );
      if (!confirmed) return;

      const result = await restoreWorldBackup(backup.id);
      await Promise.all([scanWorlds(), refreshBackups()]);
      alert(
        `Mundo restaurado: ${result.world_name}` +
        (result.backup_path ? `\nBackup previo: ${result.backup_path}` : '') +
        (result.was_running ? '\nEl servidor quedó detenido; puedes iniciarlo cuando estés listo.' : '')
      );
    } catch (error) {
      alert(`No se pudo restaurar el backup: ${error}`);
    } finally {
      setRestoringBackup(null);
    }
  };

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '24px', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: '700', marginBottom: '4px' }}>Copias de Seguridad</h2>
          <p style={{ color: 'var(--text-secondary)' }}>Gestiona y restaura backups de mundos, addons y configuración</p>
        </div>
        
        <div style={{ display: 'flex', gap: '12px' }}>
          <button className="btn btn-primary" onClick={handleCreateFullBackup} disabled={creatingBackup || serverStatus.is_running}>
            <RotateCcw size={18} className={creatingBackup ? 'animate-spin' : ''} />
            <span>Backup Completo</span>
          </button>
          <button className="btn btn-secondary" onClick={handleSelectBackupFile} disabled={creatingBackup || importingBackup}>
            <FileText size={18} />
            <span>Seleccionar Backup</span>
          </button>
          <button className="btn btn-secondary" onClick={handleSelectBackupDestination} disabled={creatingBackup || selectingBackupDest}>
            <Save size={18} />
            <span>Destino Backup</span>
          </button>
        </div>
      </div>

      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-header">
          <h2 className="card-title">Destino y rotación</h2>
        </div>
        <div className="card-content">
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(210px, 1fr))', gap: 16, alignItems: 'end' }}>
            <div>
              <label className="form-label">Conservar los últimos backups</label>
              <input className="form-input" type="number" min="1" max="1000" value={retentionCount}
                onChange={(event) => setRetentionCount(Number(event.target.value))} />
            </div>
            <div>
              <label className="form-label">Límite total (GiB; 0 = sin límite)</label>
              <input className="form-input" type="number" min="0" step="0.5" value={maxTotalGb}
                onChange={(event) => setMaxTotalGb(Number(event.target.value))} />
            </div>
            <div>
              <label className="form-label">Carpeta destino (vacío = predeterminada)</label>
              <button className="btn btn-secondary" onClick={handleSelectBackupDestination} disabled={savingPolicy || selectingBackupDest}>
                <FolderOpen size={16} /><span>{selectingBackupDest ? 'Validando...' : 'Elegir otra carpeta/disco'}</span>
              </button>
            </div>
            <button className="btn btn-primary" onClick={() => void saveBackupPolicy()} disabled={savingPolicy}>
              <Save size={16} /><span>{savingPolicy ? 'Guardando...' : 'Guardar política'}</span>
            </button>
            <button className="btn btn-secondary" onClick={() => void reviewRotation()}>
              <Trash2 size={16} /><span>Revisar rotación ({rotationCandidateCount})</span>
            </button>
          </div>
          <p style={{ color: 'var(--text-secondary)', marginTop: 12 }}>
            Antes de borrar backups antiguos, la app muestra la lista y exige confirmación. El backup completo solo se permite con el servidor detenido.
          </p>
        </div>
      </div>

      {/* Search and Filters */}
      <div className="card" style={{ marginBottom: '24px' }}>
        <div className="card-content" style={{ padding: '16px 24px' }}>
          <div style={{ display: 'flex', gap: '16px', flexWrap: 'wrap', alignItems: 'center' }}>
            <div style={{ position: 'relative', flex: 1, minWidth: '250px' }}>
              <Search className="icon" style={{ position: 'absolute', left: '12px', top: '50%', transform: 'translateY(-50%)', color: 'var(--text-muted)' }} size={18} />
              <input
                type="text"
                placeholder="Buscar backups por nombre..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                className="form-input"
                style={{ paddingLeft: '44px' }}
              />
            </div>
            <select value={typeFilter} onChange={(e) => setTypeFilter(e.target.value as any)} className="form-select" style={{ minWidth: '160px' }}>
              <option value="all">Todos los tipos</option>
              <option value="world">Mundos</option>
              <option value="addons">Addons</option>
              <option value="full">Completos</option>
              <option value="config">Configuración</option>
            </select>
            <select value={statusFilter} onChange={(e) => setStatusFilter(e.target.value as any)} className="form-select" style={{ minWidth: '160px' }}>
              <option value="all">Todos los estados</option>
              <option value="completed">Completados</option>
              <option value="in_progress">En progreso</option>
              <option value="failed">Fallidos</option>
              <option value="incomplete">Incompletos</option>
            </select>
            <span style={{ color: 'var(--text-muted)', fontSize: '0.875rem' }}>
              {filteredBackups.length} de {backups.length} backups
            </span>
          </div>
        </div>
      </div>

      {/* Backups Table */}
      <div className="card">
        <div className="table-container">
          <table className="table">
            <thead>
              <tr>
                <th style={{ width: '40px' }}></th>
                <th>Nombre</th>
                <th>Tipo</th>
                <th>Tamaño</th>
                <th>Estado</th>
                <th>Fecha</th>
                <th>Origen</th>
                <th style={{ width: '160px' }}>Acciones</th>
              </tr>
            </thead>
            <tbody>
              {filteredBackups.length === 0 ? (
                <tr>
                  <td colSpan={8} style={{ textAlign: 'center', padding: '48px' }}>
                    <div className="empty-state">
                      <Database size={64} className="empty-state-icon" />
                      <h3 className="empty-state-title">No hay backups</h3>
                      <p className="empty-state-text">
                        {backups.length === 0 
                          ? 'Crea tu primera copia de seguridad usando los botones de arriba.'
                          : 'No se encontraron backups que coincidan con los filtros.'
                        }
                      </p>
                    </div>
                  </td>
                </tr>
              ) : (
                filteredBackups.map(backup => (
                  <tr key={backup.id} style={{ opacity: selectedBackup && selectedBackup !== backup.id ? 0.5 : 1 }}>
                    <td>
                      <input
                        type="checkbox"
                        checked={selectedBackup === backup.id}
                        onChange={(e) => setSelectedBackup(e.target.checked ? backup.id : null)}
                        onClick={(e) => e.stopPropagation()}
                      />
                    </td>
                    <td>
                      <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
                        <div className="stat-icon cyan" style={{ width: '32px', height: '32px' }}>
                          <Database size={16} />
                        </div>
                        <div>
                          <div style={{ fontWeight: 500 }}>{backup.name}</div>
                          <div style={{ fontSize: '0.75rem', color: 'var(--text-muted)' }}>
                            {backup.metadata?.world_name && `Mundo: ${backup.metadata.world_name}`}
                            {backup.metadata?.addon_name && `Addon: ${backup.metadata.addon_name}`}
                          </div>
                        </div>
                      </div>
                    </td>
                    <td>
                      <span className={`badge badge-${backup.backup_type === 'world' ? 'cyan' : backup.backup_type === 'addons' ? 'purple' : backup.backup_type === 'full' ? 'orange' : 'info'}`}>
                        {getBackupTypeLabel(backup.backup_type)}
                      </span>
                    </td>
                    <td>{formatBytes(backup.size_bytes)}</td>
                    <td>
                      <span className={`badge ${backup.status === 'completed' ? 'badge-running' : backup.status === 'in_progress' ? 'badge-info' : backup.status === 'failed' ? 'badge-stopped' : 'badge-warning'}`}>
                        {getBackupStatusLabel(backup.status)}
                      </span>
                    </td>
                    <td>{formatDate(backup.created_at)}</td>
                    <td style={{ fontFamily: 'monospace', fontSize: '0.75rem', color: 'var(--text-secondary)', maxWidth: '200px', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {backup.source_path}
                    </td>
                    <td>
                      <div style={{ display: 'flex', gap: '4px' }}>
                        {backup.status === 'completed' && backup.backup_type === 'world' && (
                          <>
                            <button
                              className="btn btn-primary btn-sm btn-icon"
                              onClick={(e) => { e.stopPropagation(); handleRestore(backup); }}
                              disabled={restoringBackup === backup.id}
                              title="Restaurar"
                            >
                              <RotateCcw size={16} className={restoringBackup === backup.id ? 'animate-spin' : ''} />
                            </button>
                            <button
                              className="btn btn-secondary btn-sm btn-icon"
                              onClick={(e) => { e.stopPropagation(); handleVerify(backup.id); }}
                              disabled={verifyingBackup === backup.id}
                              title="Verificar integridad"
                            >
                              {verifyingBackup === backup.id ? <RotateCcw size={16} className="animate-spin" /> : <CheckCircle size={16} />}
                            </button>
                          </>
                        )}
                        <button
                          className="btn btn-secondary btn-sm btn-icon"
                          onClick={(e) => { e.stopPropagation(); setSelectedBackup(backup.id); setShowDetails(true); }}
                          title="Ver detalles"
                        >
                          <Eye size={16} />
                        </button>
                        <button
                          className="btn btn-danger btn-sm btn-icon"
                          onClick={(e) => { e.stopPropagation(); if (confirm(`¿Eliminar permanentemente "${backup.name}"?`)) deleteBackup(backup.id); }}
                          title="Eliminar"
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

      {/* Backup Details Modal */}
      {showDetails && selectedBackup && (
        <div className="modal-overlay" onClick={() => { setShowDetails(false); setSelectedBackup(null); }}>
          <div className="modal" style={{ maxWidth: '700px' }} onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <h3 className="modal-title">Detalles del Backup</h3>
              <button className="modal-close" onClick={() => { setShowDetails(false); setSelectedBackup(null); }}>
                <X size={20} />
              </button>
            </div>
            <div className="modal-body">
              {(() => {
                const backup = backups.find(b => b.id === selectedBackup);
                if (!backup) return null;
                return (
                  <div>
                    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: '16px' }}>
                      <div>
                        <div className="form-label">Nombre</div>
                        <div style={{ fontWeight: 500 }}>{backup.name}</div>
                      </div>
                      <div>
                        <div className="form-label">Tipo</div>
                        <span className={`badge badge-${backup.backup_type === 'world' ? 'cyan' : backup.backup_type === 'addons' ? 'purple' : backup.backup_type === 'full' ? 'orange' : 'info'}`}>
                          {getBackupTypeLabel(backup.backup_type)}
                        </span>
                      </div>
                      <div>
                        <div className="form-label">Tamaño</div>
                        <div>{formatBytes(backup.size_bytes)}</div>
                      </div>
                      <div>
                        <div className="form-label">Estado</div>
                        <span className={`badge ${backup.status === 'completed' ? 'badge-running' : backup.status === 'in_progress' ? 'badge-info' : backup.status === 'failed' ? 'badge-stopped' : 'badge-warning'}`}>
                          {getBackupStatusLabel(backup.status)}
                        </span>
                      </div>
                      <div>
                        <div className="form-label">Fecha</div>
                        <div>{formatDate(backup.created_at)}</div>
                      </div>
                      <div style={{ gridColumn: '1 / -1' }}>
                        <div className="form-label">Ruta de Origen</div>
                        <div style={{ fontFamily: 'monospace', fontSize: '0.75rem', wordBreak: 'break-all', color: 'var(--text-secondary)' }}>{backup.source_path}</div>
                      </div>
                      <div style={{ gridColumn: '1 / -1' }}>
                        <div className="form-label">Ruta del Backup</div>
                        <div style={{ fontFamily: 'monospace', fontSize: '0.75rem', wordBreak: 'break-all', color: 'var(--text-secondary)' }}>{backup.backup_path}</div>
                      </div>
                    </div>

                    {verificationResult && verificationResult.backup_path === backup.backup_path && (
                      <div style={{ marginTop: '24px', padding: '16px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)' }}>
                        <h4 style={{ marginBottom: '12px', display: 'flex', alignItems: 'center', gap: '8px' }}>
                          <CheckCircle size={18} style={{ color: verificationResult.is_complete ? 'var(--status-running)' : 'var(--status-warning)' }} />
                          Resultado de Verificación
                        </h4>
                        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: '16px', fontSize: '0.875rem' }}>
                          <div>
                            <div style={{ color: 'var(--text-muted)' }}>Archivos</div>
                            <div style={{ fontWeight: 500 }}>{verificationResult.file_count}</div>
                          </div>
                          <div>
                            <div style={{ color: 'var(--text-muted)' }}>ZIP / contenido</div>
                            <div style={{ fontWeight: 500 }}>
                              {formatBytes(verificationResult.size_bytes)} / {formatBytes(verificationResult.uncompressed_size_bytes)}
                            </div>
                          </div>
                          <div>
                            <div style={{ color: 'var(--text-muted)' }}>Estado</div>
                            <span className={`badge ${verificationResult.is_complete ? 'badge-running' : 'badge-warning'}`}>
                              {verificationResult.is_complete ? 'Completo' : 'Incompleto'}
                            </span>
                          </div>
                        </div>
                        {verificationResult.errors.length > 0 && (
                          <div style={{ marginTop: '12px', color: 'var(--status-stopped)', fontSize: '0.75rem' }}>
                            <strong>Errores:</strong>
                            <ul style={{ paddingLeft: '20px', marginTop: '4px' }}>
                              {verificationResult.errors.map((err: string, i: number) => (
                                <li key={i}>{err}</li>
                              ))}
                            </ul>
                          </div>
                        )}
                        <div style={{ marginTop: '12px', color: 'var(--text-muted)', fontSize: '0.75rem', wordBreak: 'break-all' }}>
                          {verificationResult.archive_sha256
                            ? `Manifiesto SHA-256 verificado. Hash del ZIP: ${verificationResult.archive_sha256}`
                            : 'Backup heredado: validación estructural y de tamaño; no contiene manifiesto SHA-256.'}
                        </div>
                      </div>
                    )}
                  </div>
                );
              })()}
            </div>
            <div className="modal-footer">
              <button className="btn btn-secondary" onClick={() => { setShowDetails(false); setSelectedBackup(null); }}>Cerrar</button>
            </div>
          </div>
        </div>
      )}

      {/* Quick Actions */}
      <div className="card" style={{ marginTop: '24px' }}>
        <div className="card-header">
          <h2 className="card-title">Acciones Rápidas</h2>
        </div>
        <div className="card-content">
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(250px, 1fr))', gap: '16px' }}>
            <div style={{ padding: '20px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)', textAlign: 'center' }}>
              <div className="stat-icon cyan" style={{ margin: '0 auto 12px' }}>
                <HardDrive size={24} />
              </div>
              <h4 style={{ marginBottom: '8px' }}>Backup de Mundos</h4>
              <p style={{ color: 'var(--text-secondary)', fontSize: '0.875rem', marginBottom: '16px' }}>
                Crea copias de seguridad de mundos individuales con el servidor detenido para consistencia.
              </p>
              <button className="btn btn-primary" disabled>Ir a Mundos</button>
            </div>
            <div style={{ padding: '20px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)', textAlign: 'center' }}>
              <div className="stat-icon purple" style={{ margin: '0 auto 12px' }}>
                <FolderOpen size={24} />
              </div>
              <h4 style={{ marginBottom: '8px' }}>Backup de Addons</h4>
              <p style={{ color: 'var(--text-secondary)', fontSize: '0.875rem', marginBottom: '16px' }}>
                Respalda todos los addons instalados y sus configuraciones de activación.
              </p>
              <button className="btn btn-primary" disabled>Ir a Addons</button>
            </div>
            <div style={{ padding: '20px', background: 'var(--color-primary-light)', borderRadius: '8px', border: '1px solid var(--glass-border)', textAlign: 'center' }}>
              <div className="stat-icon orange" style={{ margin: '0 auto 12px' }}>
                <Database size={24} />
              </div>
              <h4 style={{ marginBottom: '8px' }}>Backup Completo</h4>
              <p style={{ color: 'var(--text-secondary)', fontSize: '0.875rem', marginBottom: '16px' }}>
                Copia de seguridad completa de toda la carpeta del servidor (mundos, addons, configs).
              </p>
              <button className="btn btn-primary" onClick={handleCreateFullBackup} disabled={creatingBackup}>
                {creatingBackup ? 'Creando...' : 'Crear Ahora'}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}