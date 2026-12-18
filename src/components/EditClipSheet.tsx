import { useState } from "react";
import { api } from "../store";
import Sheet from "./Sheet";

interface Props {
  id: number;
  initial: string;
  onClose: () => void;
  onSaved: () => void;
}

export default function EditClipSheet({ id, initial, onClose, onSaved }: Props) {
  const [draft, setDraft] = useState(initial);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const save = async () => {
    if (!draft.trim()) {
      setError("A copy can't be empty");
      return;
    }
    setBusy(true);
    try {
      await api.updateClip(id, draft);
      onSaved();
      onClose();
    } catch (e) {
      setBusy(false);
      setError(typeof e === "string" ? e : "Couldn't save that");
    }
  };

  return (
    <Sheet title="Edit copy" onClose={onClose}>
      <textarea
        className="edit-textarea"
        value={draft}
        autoFocus
        rows={8}
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={(e) => {
          if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
            e.preventDefault();
            save();
          }
        }}
      />
      {error && <div className="settings-note">{error}</div>}
      <div className="edit-actions">
        <button className="settings-btn" onClick={onClose} disabled={busy}>
          Cancel
        </button>
        <button
          className="settings-btn primary"
          onClick={save}
          disabled={busy || !draft.trim()}
        >
          Save
        </button>
      </div>
    </Sheet>
  );
}
