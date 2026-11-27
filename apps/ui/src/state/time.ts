// Formats a session's elapsed time for the status bar as hh:mm:ss (the mockup shows 00:42:17).

function pad(value: number): string {
  return value.toString().padStart(2, '0');
}

export function formatElapsed(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  return `${pad(hours)}:${pad(minutes)}:${pad(seconds)}`;
}
