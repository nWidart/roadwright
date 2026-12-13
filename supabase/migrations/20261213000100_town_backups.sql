-- Each device writes new objects. Restoring a town never overwrites a save.
insert into storage.buckets(id, name, public, file_size_limit, allowed_mime_types)
values ('towns', 'towns', false, 52428800, array['application/json']);

create policy "Read own towns" on storage.objects for select to authenticated
using (bucket_id = 'towns' and split_part(name, '/', 1) = (select auth.uid())::text);

create policy "Add own towns" on storage.objects for insert to authenticated
with check (bucket_id = 'towns' and split_part(name, '/', 1) = (select auth.uid())::text
  and name ~ '^[0-9a-f-]{36}/[0-9a-f-]{36}\.json$');

create policy "Remove own towns" on storage.objects for delete to authenticated
using (bucket_id = 'towns' and split_part(name, '/', 1) = (select auth.uid())::text);

-- List the metadata stored with each upload without exposing the storage schema.
create function public.town_backups()
returns table(path text, saved_at timestamptz, details jsonb)
language sql stable security invoker set search_path = ''
as $$
  select name, created_at, user_metadata from storage.objects
  where bucket_id = 'towns' and split_part(name, '/', 1) = (select auth.uid())::text
  order by created_at desc, name
$$;
revoke all on function public.town_backups() from public, anon;
grant execute on function public.town_backups() to authenticated;
