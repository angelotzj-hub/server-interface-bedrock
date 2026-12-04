import { useCallback, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';

type AutomationAction = 'backup' | 'restart' | 'say' | 'save';

interface AutomationTask {
  id: string;
  name: string;
  action: AutomationAction;
  interval_minutes: number;
  enabled: boolean;
  message: string | null;
  next_run_at: string | null;
  created_at: string;
  updated_at: string;
}

interface AutomationExecution {
  id: string;
  task_id: string;
  task_name: string;
  action: AutomationAction;
  status: string;
  result: string;
  started_at: string;
  completed_at: string | null;
}

const actionLabels: Record<AutomationAction, string> = {
  backup: 'Backup mundo activo',
  restart: 'Reiniciar servidor',
  say: 'Enviar say',
  save: 'Guardar mundo',
};

const emptyForm = {
  name: '',
  action: 'backup' as AutomationAction,
  intervalMinutes: '60',
  message: '',
  enabled: true,
};

function displayDate(value: string | null) {
  return value
    ? new Date(value.includes('T') ? value : `${value.replace(' ', 'T')}Z`).toLocaleString()
    : '—';
}

function errorText(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

export function AutomationPage() {
  const [tasks, setTasks] = useState<AutomationTask[]>([]);
  const [history, setHistory] = useState<AutomationExecution[]>([]);
  const [webhookConfigured, setWebhookConfigured] = useState(false);
  const [webhookUrl, setWebhookUrl] = useState('');
  const [webhookMessage, setWebhookMessage] = useState('');
  const [webhookError, setWebhookError] = useState('');
  const [testingWebhook, setTestingWebhook] = useState(false);
  const [savingWebhook, setSavingWebhook] = useState(false);
  const [form, setForm] = useState(emptyForm);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [savingTask, setSavingTask] = useState(false);
  const [busyTaskId, setBusyTaskId] = useState<string | null>(null);
  const [runningDueTasks, setRunningDueTasks] = useState(false);
  const [pageError, setPageError] = useState('');

  const refresh = useCallback(async () => {
    const [nextTasks, nextHistory, configured] = await Promise.all([
      invoke<AutomationTask[]>('list_automation_tasks'),
      invoke<AutomationExecution[]>('list_automation_executions', { limit: 100 }),
      invoke<boolean>('get_automation_webhook_status'),
    ]);
    setTasks(nextTasks);
    setHistory(nextHistory);
    setWebhookConfigured(configured);
  }, []);

  useEffect(() => {
    void refresh().catch((error: unknown) => setPageError(errorText(error)));
    void invoke('start_automation_scheduler').catch((error: unknown) => setPageError(errorText(error)));
  }, [refresh]);

  const handleSaveWebhook = async (value = webhookUrl) => {
    setSavingWebhook(true);
    setWebhookError('');
    setWebhookMessage('');
    try {
      await invoke('save_automation_webhook', { webhookUrl: value });
      setWebhookConfigured(value.trim().length > 0);
      setWebhookUrl('');
      setWebhookMessage(value.trim() ? 'Webhook guardado localmente.' : 'Webhook eliminado.');
    } catch (error) {
      setWebhookError(errorText(error));
    } finally {
      setSavingWebhook(false);
    }
  };

  const handleTestWebhook = async () => {
    setTestingWebhook(true);
    setWebhookError('');
    setWebhookMessage('');
    try {
      setWebhookMessage(await invoke<string>('test_automation_webhook'));
    } catch (error) {
      setWebhookError(errorText(error));
    } finally {
      setTestingWebhook(false);
    }
  };

  const handleSubmitTask = async (event: React.FormEvent) => {
    event.preventDefault();
    setSavingTask(true);
    setPageError('');
    try {
      await invoke('save_automation_task', {
        id: editingId,
        name: form.name,
        action: form.action,
        intervalMinutes: Number(form.intervalMinutes),
        enabled: form.enabled,
        message: form.action === 'say' ? form.message : null,
      });
      setForm(emptyForm);
      setEditingId(null);
      await refresh();
    } catch (error) {
      setPageError(errorText(error));
    } finally {
      setSavingTask(false);
    }
  };

  const handleEdit = (task: AutomationTask) => {
    setEditingId(task.id);
    setForm({
      name: task.name,
      action: task.action,
      intervalMinutes: String(task.interval_minutes),
      message: task.message ?? '',
      enabled: task.enabled,
    });
  };

  const handleToggle = async (task: AutomationTask) => {
    setBusyTaskId(task.id);
    setPageError('');
    try {
      await invoke('set_automation_task_enabled', { taskId: task.id, enabled: !task.enabled });
      await refresh();
    } catch (error) {
      setPageError(errorText(error));
    } finally {
      setBusyTaskId(null);
    }
  };

  const handleDelete = async (task: AutomationTask) => {
    if (!window.confirm(`¿Eliminar la tarea "${task.name}"? Se conservará su historial.`)) return;
    setBusyTaskId(task.id);
    setPageError('');
    try {
      await invoke('delete_automation_task', { taskId: task.id });
      await refresh();
    } catch (error) {
      setPageError(errorText(error));
    } finally {
      setBusyTaskId(null);
    }
  };

  const handleRunDue = async () => {
    setRunningDueTasks(true);
    setPageError('');
    try {
      const count = await invoke<number>('run_due_automation_tasks');
      setWebhookMessage('');
      if (count === 0) setPageError('No hay tareas vencidas para ejecutar.');
      await refresh();
    } catch (error) {
      setPageError(errorText(error));
    } finally {
      setRunningDueTasks(false);
    }
  };

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 16, flexWrap: 'wrap', marginBottom: 24 }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: 700, marginBottom: 4 }}>Automatización</h2>
          <p style={{ color: 'var(--text-secondary)' }}>
            Programa acciones recurrentes y consulta sus ejecuciones. Los backups programados copian el mundo activo y usan el flujo en caliente si el servidor está funcionando.
          </p>
        </div>
        <button className="btn btn-secondary" onClick={handleRunDue} disabled={runningDueTasks}>
          {runningDueTasks ? 'Ejecutando…' : 'Ejecutar tareas vencidas'}
        </button>
      </div>

      {pageError && <div className="card" role="alert" style={{ padding: 16, marginBottom: 16, color: 'var(--status-stopped)' }}>{pageError}</div>}

      <section className="card" style={{ marginBottom: 24 }}>
        <div className="card-content" style={{ padding: 24 }}>
          <h3 style={{ marginTop: 0 }}>Webhook de Discord</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            La URL se guarda solo en la base SQLite local. Nunca se muestra al volver a abrir esta página.
            Estado: {webhookConfigured ? 'configurado' : 'sin configurar'}.
          </p>
          <div style={{ display: 'flex', gap: 12, flexWrap: 'wrap' }}>
            <input
              className="form-input"
              type="password"
              autoComplete="new-password"
              placeholder="https://discord.com/api/webhooks/…"
              value={webhookUrl}
              onChange={(event) => setWebhookUrl(event.target.value)}
              aria-label="URL del webhook de Discord"
              style={{ flex: 1, minWidth: 260 }}
            />
            <button className="btn btn-primary" onClick={() => handleSaveWebhook()} disabled={savingWebhook}>
              {savingWebhook ? 'Guardando…' : 'Guardar URL'}
            </button>
            <button className="btn btn-secondary" onClick={handleTestWebhook} disabled={testingWebhook || !webhookConfigured}>
              {testingWebhook ? 'Probando…' : 'Probar webhook'}
            </button>
          </div>
          <div style={{ display: 'flex', gap: 8, marginTop: 12, flexWrap: 'wrap' }}>
            <button className="btn btn-secondary" onClick={() => { setWebhookUrl(''); void handleSaveWebhook(''); }} disabled={savingWebhook || !webhookConfigured}>
              Eliminar webhook guardado
            </button>
          </div>
          {(webhookMessage || webhookError) && (
            <p role={webhookError ? 'alert' : 'status'} style={{ color: webhookError ? 'var(--status-stopped)' : 'var(--status-running)', marginBottom: 0 }}>
              {webhookError || webhookMessage}
            </p>
          )}
        </div>
      </section>

      <section className="card" style={{ marginBottom: 24 }}>
        <div className="card-content" style={{ padding: 24 }}>
          <h3 style={{ marginTop: 0 }}>{editingId ? 'Editar tarea' : 'Nueva tarea'}</h3>
          <form onSubmit={handleSubmitTask}>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(180px, 1fr))', gap: 16 }}>
              <label>
                Nombre
                <input className="form-input" required maxLength={80} value={form.name} onChange={(event) => setForm({ ...form, name: event.target.value })} />
              </label>
              <label>
                Acción
                <select className="form-select" value={form.action} onChange={(event) => setForm({ ...form, action: event.target.value as AutomationAction })}>
                  {(Object.keys(actionLabels) as AutomationAction[]).map((action) => (
                    <option key={action} value={action}>{actionLabels[action]}</option>
                  ))}
                </select>
              </label>
              <label>
                Intervalo (minutos)
                <input className="form-input" type="number" min={1} max={525600} required value={form.intervalMinutes} onChange={(event) => setForm({ ...form, intervalMinutes: event.target.value })} />
              </label>
              {form.action === 'say' && (
                <label>
                  Mensaje
                  <input className="form-input" maxLength={256} required value={form.message} onChange={(event) => setForm({ ...form, message: event.target.value })} />
                </label>
              )}
            </div>
            <label style={{ display: 'inline-flex', alignItems: 'center', gap: 8, marginTop: 16 }}>
              <input type="checkbox" checked={form.enabled} onChange={(event) => setForm({ ...form, enabled: event.target.checked })} />
              Activada
            </label>
            <div style={{ display: 'flex', gap: 12, marginTop: 16 }}>
              <button className="btn btn-primary" type="submit" disabled={savingTask}>
                {savingTask ? 'Guardando…' : editingId ? 'Actualizar tarea' : 'Crear tarea'}
              </button>
              {editingId && (
                <button className="btn btn-secondary" type="button" onClick={() => { setEditingId(null); setForm(emptyForm); }}>
                  Cancelar edición
                </button>
              )}
            </div>
          </form>
        </div>
      </section>

      <section className="card" style={{ marginBottom: 24 }}>
        <div className="table-container">
          <table className="table">
            <thead>
              <tr><th>Tarea</th><th>Acción</th><th>Intervalo</th><th>Estado</th><th>Próxima ejecución</th><th>Acciones</th></tr>
            </thead>
            <tbody>
              {tasks.length === 0 ? (
                <tr><td colSpan={6} style={{ textAlign: 'center', padding: 32 }}>Todavía no hay tareas programadas.</td></tr>
              ) : tasks.map((task) => (
                <tr key={task.id}>
                  <td>{task.name}{task.message && <div style={{ color: 'var(--text-muted)' }}>{task.message}</div>}</td>
                  <td>{actionLabels[task.action]}</td>
                  <td>Cada {task.interval_minutes} min</td>
                  <td>{task.enabled ? 'Activada' : 'Desactivada'}</td>
                  <td>{displayDate(task.next_run_at)}</td>
                  <td>
                    <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                      <button className="btn btn-secondary" onClick={() => handleToggle(task)} disabled={busyTaskId === task.id}>
                        {task.enabled ? 'Desactivar' : 'Activar'}
                      </button>
                      <button className="btn btn-secondary" onClick={() => handleEdit(task)}>Editar</button>
                      <button className="btn btn-secondary" onClick={() => handleDelete(task)} disabled={busyTaskId === task.id}>Eliminar</button>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      <section className="card">
        <div className="table-container">
          <table className="table">
            <thead>
              <tr><th>Inicio</th><th>Tarea</th><th>Acción</th><th>Resultado</th><th>Estado</th></tr>
            </thead>
            <tbody>
              {history.length === 0 ? (
                <tr><td colSpan={5} style={{ textAlign: 'center', padding: 32 }}>El historial aparecerá cuando se ejecute una tarea.</td></tr>
              ) : history.map((entry) => (
                <tr key={entry.id}>
                  <td>{displayDate(entry.started_at)}</td>
                  <td>{entry.task_name}</td>
                  <td>{actionLabels[entry.action]}</td>
                  <td>{entry.result || 'En curso…'}</td>
                  <td>{entry.status === 'completed' ? 'Completada' : entry.status === 'failed' ? 'Fallida' : 'En curso'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
}
