import type { Link } from './storage';

const url = import.meta.env.VITE_SUPABASE_URL;
export const cloudEnabled = !!(url && import.meta.env.VITE_SUPABASE_PUBLISHABLE_KEY);
// Keep Supabase's existing storage key so upgrades preserve signed-in sessions.
export const sessionKey = cloudEnabled ? 'sb-' + new URL(url).hostname.split('.')[0] + '-auth-token' : '';

// Record the intended owner even when offline or before the cloud module loads.
// The uploader separately checks the active Supabase session before sending data.
export function newLink(): Link | undefined {
  if (!cloudEnabled) return;
  try {
    const owner = JSON.parse(localStorage.getItem(sessionKey) ?? 'null')?.user?.id;
    if (typeof owner === 'string' && owner) return { owner, id: crypto.randomUUID() };
  } catch { /* Local play still works when browser storage is restricted. */ }
}
