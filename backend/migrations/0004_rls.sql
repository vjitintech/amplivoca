-- 0004: lock down direct table access on hosted Postgres (e.g. Supabase's auto-generated REST API).
-- The Amplivoca API connects as the table owner, which bypasses RLS; any other role gets no rows.
DO $$
DECLARE t record;
BEGIN
  FOR t IN SELECT tablename FROM pg_tables WHERE schemaname = 'public' LOOP
    EXECUTE format('ALTER TABLE public.%I ENABLE ROW LEVEL SECURITY', t.tablename);
  END LOOP;
END $$;
