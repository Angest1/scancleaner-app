import { formatBytes } from "../../lib/format";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";

interface QuickCleanDialogProps {
  bytes: number;
  onConfirm: () => void;
  onCancel: () => void;
}

export function QuickCleanDialog({ bytes, onConfirm, onCancel }: QuickCleanDialogProps) {
  return (
    <Modal
      title="Limpieza rápida"
      maxWidthClass="max-w-[480px]"
      onClose={onCancel}
      footer={
        <>
          <Button onClick={onCancel}>Cancelar</Button>
          <Button variant="primary" onClick={onConfirm}>
            Limpiar ahora
          </Button>
        </>
      }
    >
      <p className="m-0 text-[12.5px] text-fg-secondary text-pretty">
        Se liberarán unos <strong className="text-fg-primary">{formatBytes(bytes)}</strong>. Solo se
        eliminan elementos de nivel seguro del perfil predeterminado.
      </p>
    </Modal>
  );
}
