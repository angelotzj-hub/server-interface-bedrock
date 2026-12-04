import { useEffect, useState } from 'react';
import { 
  CheckCircle, AlertCircle, Info, AlertTriangle, X
} from 'lucide-react';

interface Toast {
  id: string;
  type: 'info' | 'success' | 'warning' | 'error';
  title: string;
  message: string;
  duration?: number;
}

interface ToastContainerProps {
  notifications: Toast[];
  onRemove: (id: string) => void;
}

export function ToastContainer({ notifications, onRemove }: ToastContainerProps) {
  return (
    <div className="toast-container">
      {notifications.map((notification) => (
        <ToastItem key={notification.id} notification={notification} onRemove={onRemove} />
      ))}
    </div>
  );
}

function ToastItem({ notification, onRemove }: { notification: Toast; onRemove: (id: string) => void }) {
  const [visible, setVisible] = useState(true);

  useEffect(() => {
    const duration = notification.duration ?? 5000;
    const timer = setTimeout(() => {
      setVisible(false);
      setTimeout(() => onRemove(notification.id), 300);
    }, duration);
    return () => clearTimeout(timer);
  }, [notification, onRemove]);

  if (!visible) return null;

  const icons = {
    success: CheckCircle,
    error: AlertCircle,
    warning: AlertTriangle,
    info: Info,
  };

  const Icon = icons[notification.type];

  return (
    <div className={`toast ${notification.type}`} style={{ animation: 'slideInRight 0.3s ease' }}>
      <Icon className="toast-icon" size={20} />
      <div className="toast-content">
        <div className="toast-title">{notification.title}</div>
        <div className="toast-message">{notification.message}</div>
      </div>
      <button className="toast-close" onClick={() => onRemove(notification.id)}>
        <X size={16} />
      </button>
    </div>
  );
}