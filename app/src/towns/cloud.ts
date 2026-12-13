import { createClient } from '@supabase/supabase-js';
import { button, element, find } from '../dom';
import { obsolete, pending, snapshot, type Backup } from './cloud-save';
import { setLink, type Database, type Save } from './storage';

const url = import.meta.env.VITE_SUPABASE_URL;
const key = import.meta.env.VITE_SUPABASE_PUBLISHABLE_KEY;
const client = createClient(url, key, {
  auth: { flowType: 'pkce', detectSessionInUrl: false },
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
  let busy = false;
  let notice = '';
  async function sync() {
    if (busy || !navigator.onLine) return;
    busy = true;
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
    } finally {
      busy = false;
    }
  }

  async function render() {
    const current = ++generation;
    const session = (await client.auth.getSession()).data.session;
    if (current !== generation) return;
    if (!playing) {
      find('#menu-google').hidden = !!session;
      find('#menu-cloud').hidden = !session;
      find('#account-hint').textContent = session ? 'Signed in' : 'Back up towns across devices';
      find('#menu-account').hidden = false;
    }
    const title = element('h3', { textContent: 'Cloud saves' });
    const status = element('p', { role: 'status', textContent: notice });
    panel.replaceChildren(title, status);
    panel.hidden = false;

    function action(text: string, run: () => Promise<void>, label = text) {
      return button(text, label, async () => {
        if (current !== generation) return;
        panel.inert = true;
        try {
          await run();
          await render();
        } catch {
          status.textContent = 'Could not reach cloud saves. Check your connection and try again.';
        } finally {
          panel.inert = false;
        }
      });
    }

    if (!session) {
      status.textContent ||= 'Sign in to back up selected towns. You can always play offline.';
      const providers: ('google' | 'apple')[] = ['google'];
      if (import.meta.env.VITE_APPLE_SIGN_IN === 'true') providers.push('apple');
      for (const provider of providers) {
        const label = provider === 'google' ? 'Continue with Google' : 'Continue with Apple';
        panel.append(action(label, () => signIn(provider)));
      }
      return;
    }
    const owner = session.user.id;
    const local = await db.getAll('towns');
    if (current !== generation) return;
    status.textContent ||= navigator.onLine ? 'Choose towns to back up. Restoring adds a local copy.' : 'Offline. Backups will retry when connected.';
    panel.append(element('small', { textContent: session.user.email ?? 'Signed in' }),
      action('Sign out', async () => {
        const { error } = await client.auth.signOut({ scope: 'local' });
        if (error) throw error;
        notice = '';
      }), action('Sync now', sync));
    const list = element('ul');
    panel.append(list);
    for (const save of local) {
      if (save.raw !== undefined) continue;
      const linked = save.link?.owner === owner;
      const name = save.name || 'My town';
      const row = element('li');
      const info = element('div', { textContent: name });
      if (linked) info.append(element('small', { textContent: pending(save, owner) ? 'Pending' : 'Backed up' }));
      const text = linked ? 'Stop backup' : 'Back up';
      row.append(info, action(text, async () => {
        await setLink(db, save, linked ? undefined : { owner, id: crypto.randomUUID() });
        if (!linked) await sync();
      }, text + ' ' + name));
      list.append(row);
    }
    try {
      const rows = await historyFor(owner);
      if (current !== generation || !rows.length) return;
      panel.append(element('h3', { textContent: 'Restore a copy' }));
      const backups = element('ul');
      panel.append(backups);
      for (const backup of rows) {
        const name = backup.title || 'My town';
        const row = element('li');
        const info = element('div', { textContent: name });
        info.append(element('small', { textContent: new Date(backup.savedAt).toLocaleString() + ' · Format ' + backup.format }));
        row.append(info, button('Restore', 'Restore ' + name, () => restore(name, async () => {
          const { data, error } = await bucket.download(backup.path);
          if (error) throw error;
          return data.text();
        })));
        backups.append(row);
      }
    } catch {
      status.textContent = 'Cloud history unavailable. Local towns are still available.';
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
    client.auth.onAuthStateChange(() => { setTimeout(() => void render()); });
  }
  const retry = async () => {
    await sync();
    if (!playing) await render();
  };
  window.addEventListener('online', retry);
  if (playing) window.setInterval(retry, 300000);
  await retry();
  return render;
}
