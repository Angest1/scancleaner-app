import { useState } from "react";
import { Button } from "../ui/Button";
import { CheckRow } from "../ui/FormFields";
import { Modal } from "../ui/Modal";

interface CloseDialogProps {
  onChoose: (toTray: boolean, remember: boolean) => void;
  onCancel: () => void;
}

export function CloseDialog({ onChoose, onCancel }: CloseDialogProps) {
  const [remember, setRemember] = useState(true);
  return (
    <Modal
      title="¿Qué quieres hacer al cerrar la ventana?"
      maxWidthClass="max-w-[480px]"
      onClose={onCancel}
      footer={
        <>
          <Button onClick={() => onChoose(false, remember)}>Salir</Button>
          <Button variant="primary" onClick={() => onChoose(true, remember)}>
            Minimizar a la bandeja
          </Button>
        </>
      }
    >
      <p className="m-0 text-[12.5px] text-fg-secondary text-pretty">
        En la bandeja, ScanCleaner mantiene el índice al día y te avisa si queda poco espacio. Las
        limpiezas programadas se ejecutan en ambos casos.
      </p>
      <CheckRow
        label="Recordar mi elección"
        hint="Puedes cambiarla en Ajustes, en «Segundo plano»."
        checked={remember}
        onChange={setRemember}
      />
    </Modal>
  );
}
