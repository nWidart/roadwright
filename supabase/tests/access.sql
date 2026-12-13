-- Run against a disposable database after the migration.
begin;
set local role authenticated;
select set_config('request.jwt.claim.sub','11111111-1111-4111-8111-111111111111',true);
insert into storage.objects(bucket_id,name,user_metadata) values
 ('towns',auth.uid()::text || '/22222222-2222-4222-8222-222222222222.json','{"title":"Test"}');
do $$
begin
  if (select count(*) from public.town_backups()) <> 1 then raise exception 'missing own town'; end if;
  update storage.objects set user_metadata='{}' where bucket_id='towns';
  if found then raise exception 'can overwrite a revision'; end if;
  perform set_config('request.jwt.claim.sub','33333333-3333-4333-8333-333333333333',true);
  if exists(select from public.town_backups()) or exists(select from storage.objects where bucket_id='towns')
    then raise exception 'can read another account'; end if;
  delete from storage.objects where bucket_id='towns';
  if found then raise exception 'can delete another account'; end if;
  begin
    insert into storage.objects(bucket_id,name) values
      ('towns','11111111-1111-4111-8111-111111111111/44444444-4444-4444-8444-444444444444.json');
    raise exception 'can write to another account';
  exception when insufficient_privilege then null;
  end;
end $$;
rollback;
