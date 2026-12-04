export function formatBytes(bytes: number): string {
  if (bytes === 0) return '0 B';
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
}

export function formatDuration(seconds: number): string {
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const secs = seconds % 60;
  
  if (hours > 0) return `${hours}h ${minutes}m ${secs}s`;
  if (minutes > 0) return `${minutes}m ${secs}s`;
  return `${secs}s`;
}

export function formatDate(dateString: string): string {
  const date = new Date(dateString);
  return date.toLocaleDateString('es-ES', {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function getAddonTypeLabel(type: string): string {
  const labels: Record<string, string> = {
    behavior_pack: 'Behavior Pack',
    resource_pack: 'Resource Pack',
    both: 'Ambos (BP + RP)',
    unknown: 'Desconocido',
  };
  return labels[type] || type;
}

export function getAddonTypeColor(type: string): string {
  const colors: Record<string, string> = {
    behavior_pack: 'purple',
    resource_pack: 'cyan',
    both: 'orange',
    unknown: 'gray',
  };
  return colors[type] || 'gray';
}

export function getBackupTypeLabel(type: string): string {
  const labels: Record<string, string> = {
    world: 'Mundo',
    addons: 'Addons',
    full: 'Completo',
    config: 'Configuración',
  };
  return labels[type] || type;
}

export function getBackupStatusLabel(status: string): string {
  const labels: Record<string, string> = {
    completed: 'Completado',
    in_progress: 'En progreso',
    failed: 'Fallido',
    incomplete: 'Incompleto',
  };
  return labels[status] || status;
}

export function getLogLevelColor(level: string): string {
  const colors: Record<string, string> = {
    error: 'text-error',
    warn: 'text-warning',
    info: 'text-secondary',
    debug: 'text-muted',
    command: 'text-cyan',
    output: 'text-primary',
  };
  return colors[level] || 'text-primary';
}

export function getLogSourceColor(source: string): string {
  const colors: Record<string, string> = {
    server: 'text-cyan',
    playit: 'text-purple',
    system: 'text-muted',
  };
  return colors[source] || 'text-primary';
}