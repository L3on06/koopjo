import Sheet from "./Sheet";

interface Props {
  version: string;
  previous: string;
  notes: string;
  onClose: () => void;
}

/** Shown once after Koopjo starts on a new version, with the release notes
 *  saved by the in-app updater when there are any. */
export default function WhatsNewSheet({ version, previous, notes, onClose }: Props) {
  const trimmed = notes.trim();
  return (
    <Sheet title={`Updated to Koopjo ${version}`} onClose={onClose}>
      <div className="whats-new-body">
        {trimmed ? (
          <>
            <div className="whats-new-lead">What&apos;s new since {previous}:</div>
            <div className="whats-new-notes">{trimmed}</div>
          </>
        ) : (
          <p className="whats-new-lead">
            Koopjo is now running version {version}. You were on {previous}.
          </p>
        )}
      </div>
      <div className="edit-actions">
        <button className="settings-btn primary" onClick={onClose}>
          Got it
        </button>
      </div>
    </Sheet>
  );
}
