import { sessionKey } from './cloud-account';
import { createClient } from '@supabase/supabase-js';
import { button, element, find } from '../dom';
import { obsolete, pending, snapshot, type Backup } from './cloud-save';
import { setLink, type Database, type Save } from './storage';

const url = import.meta.env.VITE_SUPABASE_URL;
const key = import.meta.env.VITE_SUPABASE_PUBLISHABLE_KEY;
const client = createClient(url, key, {
  auth: { storageKey: sessionKey, flowType: 'pkce', detectSessionInUrl: false },
});
const bucket = client.storage.from('towns');

async function signIn(provider: 'google' | 'apple') {
  const { error } = await client.auth.signInWithOAuth({
    provider, options: { redirectTo: location.origin + location.pathname },
  });
  if (error) throw error;
}

async function historyFor(owner: string): Promise<Backup[]> {
  const { data, error } = await client.rpc('town_backups');
  if (error) throw error;
  return data.filter((row: { path: string }) => row.path.startsWith(owner + '/'))
    .map(({ path, saved_at, details }: { path: string; saved_at: string; details: Backup }) =>
      ({ ...details, path, savedAt: saved_at }));
}

async function upload(db: Database, save: Save, owner: string) {
  const link = save.link;
  if (!link || !pending(save, owner)) return;
  const { body, metadata } = await snapshot(save, find('#build-id').textContent!);
  // A tab may have closed after upload but before recording the receipt.
  const path = owner + '/' + crypto.randomUUID() + '.json';
  const history = await historyFor(owner);
  if (!history.some(row => row.id === link.id && row.revision === save.revision)) {
    const { error } = await bucket.upload(path, body, { metadata, upsert: false });
    if (error) throw error;
  }
  await setLink(db, save, { ...link, revision: save.revision });
  const old = obsolete(await historyFor(owner), link.id, metadata.format);
  if (old.length) await bucket.remove(old);
}

export async function setupCloud(db: Database, playing: boolean, restore: (name: string, read: () => Promise<string>) => void) {
  const panel = find('#cloud');
  let generation = 0;
  let uploads = Promise.resolve();
  let notice = '';
  function sync() {
    uploads = uploads.then(uploadPending);
    return uploads;
  }

  async function uploadPending() {
    if (!navigator.onLine) return;
    try {
      const owner = (await client.auth.getSession()).data.session?.user.id;
      if (!owner) return;
      notice = '';
      for (const save of await db.getAll('towns')) {
        if (!pending(save, owner)) continue;
        try {
          await upload(db, save, owner);
        } catch (error) {
          if (!(error instanceof Error && error.message === 'size')) throw error;
          notice = 'A town exceeds the 50 MB cloud limit. Export it locally.';
        }
      }
    } catch {
      notice = 'Backup pending. Your local towns are safe. Retry when connected.';
    }
  }

  async function render() {
    const current = ++generation;
    const session = (await client.auth.getSession()).data.session;
    if (current !== generation) return;
    if (!playing) {
      find('#menu-google').hidden = !!session;
      find('#menu-cloud').hidden = !session;
      find('#account-hint').textContent = session ? 'Signed in' : 'New towns back up automatically';
      find('#menu-account').hidden = false;
    }
    const history = find('#backup-history');
    const importButton = find('#town-import');
    const status = element('p', { role: 'status', textContent: notice });
    const account = element('div', { className: 'save-account' });
    account.append(element('h3', { textContent: 'Cloud saves' }));
    panel.replaceChildren(account, status);
    panel.hidden = playing && !session;
    history.replaceChildren();
    history.hidden = !session;
    importButton.textContent = session ? 'Upload save' : 'Import file…';
    importButton.classList.toggle('ui-primary', !!session);
    const cards = new Map(Array.from(document.querySelectorAll<HTMLElement>('#town-list > li'),
      row => [row.dataset.key, row]));
    for (const card of cards.values()) {
      card.querySelector('.save-state')?.remove();
      card.querySelector('.backup-action')?.remove();
    }

    function action(text: string, run: () => Promise<void>, label = text) {
      const control = button(text, label, async () => {
        if (current !== generation) return;
        control.disabled = true;
        try {
          await run();
          await render();
        } catch {
          status.textContent = 'Could not update cloud saves. Reopen this window and try again.';
        } finally {
          control.disabled = false;
        }
      });
      return control;
    }

    if (!session) {
      status.textContent ||= 'Sign in to back up new towns automatically. Existing towns stay local until you upload them.';
      const providers: ('google' | 'apple')[] = ['google'];
      if (import.meta.env.VITE_APPLE_SIGN_IN === 'true') providers.push('apple');
      for (const provider of providers) {
        const label = provider === 'google' ? 'Continue with Google' : 'Continue with Apple';
        account.append(action(label, () => signIn(provider)));
      }
      return;
    }
    const owner = session.user.id;
    account.append(element('span', { textContent: session.user.email ?? 'Signed in' }),
      action('Sync now', sync), action('Sign out', async () => {
        const { error } = await client.auth.signOut({ scope: 'local' });
        if (error) throw error;
        notice = '';
      }));
    status.textContent ||= navigator.onLine
      ? 'New towns and imported saves back up automatically. Upload an older town to include it.'
      : 'Offline. New saves stay on this device and will upload when you reconnect.';
    if (!find<HTMLDialogElement>('#library').open) return;
    const local = await db.getAll('towns');
    if (current !== generation) return;
    for (const save of local) {
      const card = cards.get(save.key);
      if (!card || save.raw !== undefined) continue;
      const linked = save.link?.owner === owner;
      const otherAccount = save.link && !linked;
      const name = save.name || 'My town';
      const waiting = pending(save, owner);
      card.querySelector('.town-info')!.append(element('span', {
        className: 'save-state' + (waiting ? ' waiting' : linked ? ' synced' : ''),
        textContent: otherAccount ? 'Linked to another account' : waiting ? 'Upload pending' : linked ? 'Local + cloud' : 'Local only',
      }));
      if (otherAccount) continue;
      const text = linked ? 'Stop backup' : 'Upload';
      const control = action(text, async () => {
        await setLink(db, save, linked ? undefined : { owner, id: crypto.randomUUID() });
        if (!linked) await sync();
      }, text + ' ' + name);
      control.className = 'backup-action';
      card.querySelector('.town-open')!.after(control);
    }

    const heading = element('h3', { textContent: 'Cloud history' });
    const help = element('p', { textContent: 'Loading backups…' });
    history.append(heading, help);
    if (!navigator.onLine) {
      help.textContent = 'Reconnect to restore a backup.';
      return;
    }
    try {
      const rows = await historyFor(owner);
      if (current !== generation) return;
      help.textContent = rows.length ? 'Restore creates a separate local copy.' : 'No cloud backups yet.';
      const backups = element('ul');
      history.append(backups);
      const groups = new Map<string, Backup[]>();
      for (const backup of rows) {
        const versions = groups.get(backup.id) ?? [];
        versions.push(backup);
        groups.set(backup.id, versions);
      }
      function versionRow(backup: Backup) {
        const name = backup.title || 'My town';
        const row = element('li');
        const info = element('div');
        info.append(element('strong', { textContent: name }),
          element('small', { textContent: new Date(backup.savedAt).toLocaleString() }));
        row.append(info, button('Restore', 'Restore ' + name, () => restore(name, async () => {
          const { data, error } = await bucket.download(backup.path);
          if (error) throw error;
          return data.text();
        })));
        return row;
      }
      for (const [latest, ...older] of groups.values()) {
        const row = versionRow(latest);
        if (older.length) {
          const details = element('details');
          const versions = element('ul');
          versions.append(...older.map(versionRow));
          details.append(element('summary', { textContent: `Earlier versions (${older.length})` }), versions);
          row.append(details);
        }
        backups.append(row);
      }
    } catch {
      help.textContent = 'Cloud history unavailable. Local towns are still available.';
    }
  }

  if (!playing) {
    const google = find<HTMLButtonElement>('#menu-google');
    google.onclick = async () => {
      google.disabled = true;
      try {
        await signIn('google');
      } catch {
        find('#account-hint').textContent = 'Could not start sign-in. Please try again.';
      } finally {
        google.disabled = false;
      }
    };
    const code = new URLSearchParams(location.search).get('code');
    if (code) {
      history.replaceState(null, '', location.pathname);
      const { error } = await client.auth.exchangeCodeForSession(code);
      if (error) notice = 'Sign-in expired. Please try again.';
      find('#load-game').click();
    }
  }
  const refresh = async () => {
    if (find<HTMLDialogElement>('#library').open) void render();
    await sync();
    if (find<HTMLDialogElement>('#library').open) await render();
  };
  client.auth.onAuthStateChange(() => { setTimeout(() => void render(), 0); });
  window.addEventListener('online', refresh);
  if (playing) window.setInterval(refresh, 300000);
  void refresh();
  return refresh;
}
