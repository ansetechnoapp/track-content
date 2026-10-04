"use client";

export default function ToolsQueryError({
  title,
  message,
  isRetrying,
  onRetry,
  secondaryAction,
}: {
  title: string;
  message: string;
  isRetrying: boolean;
  onRetry: () => void;
  secondaryAction?: { label: string; onClick: () => void };
}) {
  return (
    <div className="tools-query-error" role="alert">
      <strong>{title}</strong>
      <p>{message}</p>
      <button type="button" onClick={onRetry} disabled={isRetrying}>
        {isRetrying ? "Nouvel essai…" : "Réessayer"}
      </button>
      {secondaryAction ? (
        <button type="button" onClick={secondaryAction.onClick} disabled={isRetrying}>
          {secondaryAction.label}
        </button>
      ) : null}
    </div>
  );
}
