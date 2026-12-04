import { useCallback, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { AlertCircle, CheckCircle, CircleHelp, RefreshCw, ShieldAlert, Stethoscope } from 'lucide-react';

type Finding = {
  id: string;
  title: string;
  severity: 'success' | 'info' | 'warning' | 'error';
  message: string;
  safe_action: string | null;
};

type DoctorReport = {
  checked_at: string;
  findings: Finding[];
};

const severityStyles: Record<Finding['severity'], { label: string; color: string; icon: typeof CheckCircle }> = {
  success: { label: 'Correcto', color: 'var(--status-running)', icon: CheckCircle },
  info: { label: 'Información', color: 'var(--text-secondary)', icon: CircleHelp },
  warning: { label: 'Aviso', color: 'var(--status-warning)', icon: ShieldAlert },
  error: { label: 'Problema', color: 'var(--status-stopped)', icon: AlertCircle },
};

export function DoctorPage() {
  const [report, setReport] = useState<DoctorReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');

  const check = useCallback(async () => {
    setLoading(true);
    setError('');
    try {
      const result = await invoke<DoctorReport>('get_doctor_report');
      setReport(result);
    } catch (reason) {
      setReport(null);
      setError(`No se pudieron completar los diagnósticos: ${String(reason)}`);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void check();
  }, [check]);

  const errors = report?.findings.filter((item) => item.severity === 'error').length ?? 0;
  const warnings = report?.findings.filter((item) => item.severity === 'warning').length ?? 0;

  return (
    <div className="page">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 16, flexWrap: 'wrap', marginBottom: 24 }}>
        <div>
          <h2 style={{ fontSize: '1.5rem', fontWeight: 700, marginBottom: 4 }}>
            <Stethoscope size={24} style={{ verticalAlign: 'middle', marginRight: 9 }} />
            Doctor del servidor
          </h2>
          <p style={{ color: 'var(--text-secondary)' }}>
            Diagnósticos locales de configuración y estado. No inicia procesos ni modifica el firewall o los archivos del servidor.
          </p>
        </div>
        <button className="btn btn-primary" onClick={() => void check()} disabled={loading}>
          <RefreshCw size={18} className={loading ? 'animate-spin' : ''} />
          {loading ? 'Comprobando…' : 'Volver a comprobar'}
        </button>
      </div>

      {error && (
        <div className="card" role="alert" style={{ marginBottom: 16, borderColor: 'var(--status-stopped)' }}>
          <div className="card-content" style={{ color: 'var(--status-stopped)' }}>{error}</div>
        </div>
      )}

      {report && (
        <>
          <div className="card" style={{ marginBottom: 16 }}>
            <div className="card-content" style={{ display: 'flex', gap: 24, flexWrap: 'wrap', alignItems: 'center' }}>
              <strong>{report.findings.length} comprobaciones</strong>
              <span style={{ color: 'var(--status-stopped)' }}>{errors} problemas</span>
              <span style={{ color: 'var(--status-warning)' }}>{warnings} avisos</span>
              <span style={{ color: 'var(--text-muted)', marginLeft: 'auto' }}>
                {report.checked_at ? new Date(report.checked_at).toLocaleString() : 'Hora no disponible'}
              </span>
            </div>
          </div>

          <div style={{ display: 'grid', gap: 12 }}>
            {report.findings.map((item) => {
              const style = severityStyles[item.severity] ?? severityStyles.info;
              const Icon = style.icon;
              return (
                <article className="card" key={item.id}>
                  <div className="card-content" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: 16 }}>
                    <div style={{ display: 'flex', alignItems: 'flex-start', gap: 12 }}>
                      <Icon size={20} color={style.color} style={{ flex: '0 0 auto', marginTop: 2 }} />
                      <div>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 9, flexWrap: 'wrap' }}>
                          <h3 style={{ margin: 0, fontSize: '1rem' }}>{item.title}</h3>
                          <span style={{ color: style.color, fontWeight: 700, fontSize: '0.8rem' }}>{style.label}</span>
                        </div>
                        <p style={{ color: 'var(--text-secondary)', margin: '7px 0 0', lineHeight: 1.5 }}>{item.message}</p>
                      </div>
                    </div>
                    {item.safe_action === 'configure-server' && (
                      <button
                        className="btn btn-secondary"
                        onClick={() => window.dispatchEvent(new Event('sbi-open-setup-wizard'))}
                        style={{ flex: '0 0 auto' }}
                      >
                        Arreglar
                      </button>
                    )}
                  </div>
                </article>
              );
            })}
          </div>
        </>
      )}

      <div style={{ marginTop: 20, color: 'var(--text-muted)', fontSize: '0.85rem' }}>
        Las reglas del Firewall de Windows se inspeccionan en modo de solo lectura. Si falta una regla, pide a un administrador que la revise; Doctor nunca la crea ni la modifica.
      </div>
    </div>
  );
}
