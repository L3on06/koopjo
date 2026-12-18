import { useEffect, useState } from "react";
import { imageDataCached } from "../store";
import type { ClipEntry } from "../types";

/** How long ago an entry was copied: "now", "12m", "3h", or a date. */
export function relativeTime(ms: number): string {
  const diff = Date.now() - ms;
  if (diff < 60_000) return "now";
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)}m`;
  if (diff < 86_400_000) return `${Math.floor(diff / 3_600_000)}h`;
  const d = new Date(ms);
  return `${d.getMonth() + 1}/${d.getDate()}`;
}

interface Props {
  entry: ClipEntry;
  selected: boolean;
  checked: boolean;
  onClick: () => void;
  onToggleCheck: () => void;
  onToggleSave: () => void;
  onContextMenu: (e: React.MouseEvent) => void;
}

export default function ClipCard({
  entry,
  selected,
  checked,
  onClick,
  onToggleCheck,
  onToggleSave,
  onContextMenu,
}: Props) {
  const isImage = entry.kind === "image";
  const [src, setSrc] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (!isImage) return;
    let alive = true;
    imageDataCached(entry.content)
      .then((s) => alive && setSrc(s))
      .catch(() => alive && setFailed(true));
    return () => {
      alive = false;
    };
  }, [entry.content, isImage]);

  return (
    <div
      className={`clip${selected ? " selected" : ""}${checked ? " checked" : ""}`}
      data-clip-id={entry.id}
      onClick={onClick}
      onContextMenu={onContextMenu}
      title="Click to copy back to the clipboard"
    >
      <input
        type="checkbox"
        className="clip-check"
        checked={checked}
        aria-label="Select copy"
        title="Select"
        onClick={(e) => e.stopPropagation()}
        onChange={onToggleCheck}
      />
      <span className="clip-time">{relativeTime(entry.createdAt)}</span>
      {isImage ? (
        failed ? (
          <div className="clip-text clip-missing">Image unavailable</div>
        ) : src ? (
          <img className="clip-image" src={src} alt="" draggable={false} />
        ) : (
          <div className="clip-image clip-image-loading" />
        )
      ) : (
        <div className="clip-text">{entry.content}</div>
      )}
      <button
        className={`clip-save${entry.saved ? " saved" : ""}`}
        title={entry.saved ? "Remove from saved" : "Save"}
        aria-label={entry.saved ? "Remove from saved" : "Save"}
        aria-pressed={entry.saved}
        onClick={(e) => {
          e.stopPropagation();
          onToggleSave();
        }}
      >
        <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden>
          <path
            d="M8 1.6l1.9 3.9 4.3.6-3.1 3 .7 4.3L8 11.4l-3.8 2 .7-4.3-3.1-3 4.3-.6z"
            fill={entry.saved ? "currentColor" : "none"}
            stroke="currentColor"
            strokeWidth="1.2"
            strokeLinejoin="round"
          />
        </svg>
      </button>
    </div>
  );
}
