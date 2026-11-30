import type { QuitChoice } from "../../lib/ipcBackgroundTypes";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";

export function QuitBusyDialog({ onChoose }: { onChoose: (choice: QuitChoice) => void }) {
  return (
    <Modal
      title="Hay una limpieza en curso"
      maxWidthClass="max-w-[560px]"
      onClose={() => onChoose("cancel")}
      footer={
        <div className="flex items-center justify-end flex-wrap gap-2">
          <Button onClick={() => onChoose("cancel")}>Cancelar</Button>
          <Button onClick={() => onChoose("stop")}>Detener después del ítem actual</Button>
          <Button variant="primary" onClick={() => onChoose("wait")}>
            Esperar a que termine
          </Button>
        </div>
      }
    >
      <p className="m-0 text-[12.5px] text-fg-secondary text-pretty">
        El ítem que se está limpiando siempre se completa. Si la detienes, los demás no se tocan;
        una operación con la Papelera es un solo ítem.
      </p>
    </Modal>
  );
}
