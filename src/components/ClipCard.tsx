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
  onClick: () => void;
  onContextMenu: (e: React.MouseEvent) => void;
}

export default function ClipCard({ entry, selected, onClick, onContextMenu }: Props) {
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
      className={`clip${selected ? " selected" : ""}`}
      data-clip-id={entry.id}
      onClick={onClick}
      onContextMenu={onContextMenu}
      title="Click to copy back to the clipboard"
    >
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
    </div>
  );
}
