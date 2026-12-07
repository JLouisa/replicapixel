-- Read-only check of the production database before the first deploy with
-- the SeaORM migrations (which replaced Prisma):
--
--   psql "<production DATABASE_URL>" -P pager=off -f docs/prod-precheck.sql
--
-- Connect as the app does, so the same schema is checked. It runs in a READ
-- ONLY transaction that is rolled back, so nothing can change. It checks that
--   1. every migration recorded in seaql_migrations still exists in the code
--      (otherwise `db migrate`, and so the server, refuses to start);
--   2. existing tables have the columns, types and NOT NULLs the migrations
--      describe, and enum types all their values: the migrations skip what
--      already exists, so they would not fix a difference;
--   3. no duplicate rows block the unique indexes the migrations add when
--      they are missing (a failed index rolls the whole migration back).
--
-- One row per finding, the verdict first:
--   FAIL  the deploy would fail, or the app would meet a schema it does not expect
--   WARN  worth a look; the deploy works
--   INFO  created by the migrations at deploy
--   OK    nothing to do
--
-- Back the database up before deploying, e.g.
--   pg_dump -Fc "<production DATABASE_URL>" -f before-seaorm.dump
--
-- The expected schema below is what a fresh database gets from the
-- migrations in migration/src.

BEGIN TRANSACTION READ ONLY;
SET LOCAL statement_timeout = '2min';

WITH
-- The migrations of migration/src/lib.rs, in order.
known_migrations (version) AS (VALUES
  ('m20220101_000001_users'),
  ('m20250401_004001_training_models'),
  ('m20250716_000001_create_user_credits'),
  ('m20250716_000002_create_user_settings'),
  ('m20250716_000003_create_o_auth2_sessions'),
  ('m20250716_000004_create_plans'),
  ('m20250716_000005_create_plans_translations'),
  ('m20250716_000006_create_packs'),
  ('m20250716_000007_create_packs_translations'),
  ('m20250716_000008_create_images'),
  ('m20250716_000009_create_videos'),
  ('m20250716_000010_create_transactions'),
  ('m20250716_000011_create_feature_requests'),
  ('m20250716_000012_create_feature_votes'),
  ('m20250716_000013_create_notifications'),
  ('m20250716_000014_create_handled_stripe_events'),
  ('m20250716_000015_create_handled_fal_events'),
  ('m20261204_000001_website_image_keys')
),
expected_columns (tbl, col, typ, not_null) AS (VALUES
  ('FeatureRequest',        'created_at',                 'timestamp with time zone', true),
  ('FeatureRequest',        'description',                'text', true),
  ('FeatureRequest',        'id',                         'integer', true),
  ('FeatureRequest',        'status',                     'feature_status', true),
  ('FeatureRequest',        'title',                      'character varying(255)', true),
  ('FeatureRequest',        'updated_at',                 'timestamp with time zone', true),
  ('FeatureRequest',        'user_id',                    'integer', true),
  ('FeatureRequest',        'votes',                      'integer', true),
  ('FeatureVote',           'created_at',                 'timestamp with time zone', true),
  ('FeatureVote',           'feature_request_id',         'integer', true),
  ('FeatureVote',           'id',                         'integer', true),
  ('FeatureVote',           'updated_at',                 'timestamp with time zone', true),
  ('FeatureVote',           'user_id',                    'integer', true),
  ('Images',                'alt',                        'text', true),
  ('Images',                'content_type',               'image_format', true),
  ('Images',                'created_at',                 'timestamp with time zone', true),
  ('Images',                'deleted_at',                 'timestamp with time zone', false),
  ('Images',                'fal_ai_request_id',          'character varying(255)', false),
  ('Images',                'height',                     'integer', false),
  ('Images',                'id',                         'integer', true),
  ('Images',                'image_cost',                 'integer', true),
  ('Images',                'image_s3_key',               'character varying(255)', true),
  ('Images',                'image_size',                 'image_size', true),
  ('Images',                'image_url_fal',              'text', false),
  ('Images',                'is_favorite',                'boolean', true),
  ('Images',                'num_inference_steps',        'integer', true),
  ('Images',                'pack_id',                    'integer', false),
  ('Images',                'pid',                        'uuid', true),
  ('Images',                'status',                     'status', true),
  ('Images',                'sys_prompt',                 'text', true),
  ('Images',                'training_model_id',          'integer', false),
  ('Images',                'updated_at',                 'timestamp with time zone', true),
  ('Images',                'user_id',                    'integer', true),
  ('Images',                'user_prompt',                'text', true),
  ('Images',                'width',                      'integer', false),
  ('Notification',          'created_at',                 'timestamp with time zone', true),
  ('Notification',          'id',                         'integer', true),
  ('Notification',          'link',                       'text', false),
  ('Notification',          'message',                    'character varying(255)', true),
  ('Notification',          'pid',                        'uuid', true),
  ('Notification',          'read',                       'boolean', true),
  ('Notification',          'type',                       'notification', true),
  ('Notification',          'updated_at',                 'timestamp with time zone', true),
  ('Notification',          'user_id',                    'integer', true),
  ('Packs',                 'created_at',                 'timestamp with time zone', true),
  ('Packs',                 'credits',                    'integer', true),
  ('Packs',                 'features',                   'text[]', false),
  ('Packs',                 'full_description',           'text', true),
  ('Packs',                 'id',                         'integer', true),
  ('Packs',                 'images',                     'text[]', false),
  ('Packs',                 'main_image',                 'text', true),
  ('Packs',                 'num_images',                 'integer', true),
  ('Packs',                 'num_inference_steps',        'integer', true),
  ('Packs',                 'pack_prompts',               'text', true),
  ('Packs',                 'pid',                        'uuid', true),
  ('Packs',                 'popular',                    'boolean', true),
  ('Packs',                 'short_description',          'character varying(255)', true),
  ('Packs',                 'stars',                      'integer', true),
  ('Packs',                 'title',                      'character varying(255)', true),
  ('Packs',                 'title_url',                  'character varying(255)', true),
  ('Packs',                 'updated_at',                 'timestamp with time zone', true),
  ('Packs',                 'used',                       'integer', true),
  ('Packs_translations',    'created_at',                 'timestamp with time zone', true),
  ('Packs_translations',    'features',                   'text[]', false),
  ('Packs_translations',    'full_description',           'text', true),
  ('Packs_translations',    'id',                         'integer', true),
  ('Packs_translations',    'language',                   'language', true),
  ('Packs_translations',    'pack_id',                    'integer', true),
  ('Packs_translations',    'short_description',          'character varying(255)', true),
  ('Packs_translations',    'title',                      'character varying(255)', true),
  ('Packs_translations',    'updated_at',                 'timestamp with time zone', true),
  ('Plans',                 'category',                   'plan_category', true),
  ('Plans',                 'created_at',                 'timestamp with time zone', true),
  ('Plans',                 'credit_amount',              'integer', true),
  ('Plans',                 'credit_amount_plus',         'integer', false),
  ('Plans',                 'cta',                        'character varying(255)', true),
  ('Plans',                 'features',                   'text[]', false),
  ('Plans',                 'id',                         'integer', true),
  ('Plans',                 'is_popular',                 'boolean', true),
  ('Plans',                 'model_amount',               'integer', true),
  ('Plans',                 'model_amount_plus',          'integer', false),
  ('Plans',                 'name',                       'text', true),
  ('Plans',                 'pid',                        'uuid', true),
  ('Plans',                 'plan_name',                  'plan_names', true),
  ('Plans',                 'price_cents',                'bigint', true),
  ('Plans',                 'stripe_price_id',            'text', true),
  ('Plans',                 'subtitle',                   'character varying(255)', true),
  ('Plans',                 'updated_at',                 'timestamp with time zone', true),
  ('Plans_translations',    'created_at',                 'timestamp with time zone', true),
  ('Plans_translations',    'cta',                        'character varying(255)', true),
  ('Plans_translations',    'features',                   'text[]', false),
  ('Plans_translations',    'id',                         'integer', true),
  ('Plans_translations',    'language',                   'language', true),
  ('Plans_translations',    'name',                       'character varying(255)', true),
  ('Plans_translations',    'plan_id',                    'integer', true),
  ('Plans_translations',    'subtitle',                   'character varying(255)', true),
  ('Plans_translations',    'updated_at',                 'timestamp with time zone', true),
  ('TrainingModels',        'age',                        'integer', true),
  ('TrainingModels',        'bald',                       'boolean', true),
  ('TrainingModels',        'basedOn',                    'based_on', true),
  ('TrainingModels',        'create_mask',                'boolean', true),
  ('TrainingModels',        'created_at',                 'timestamp with time zone', true),
  ('TrainingModels',        'deleted_at',                 'timestamp with time zone', false),
  ('TrainingModels',        'ethnicity',                  'ethnicity', true),
  ('TrainingModels',        'eye_color',                  'eye_color', true),
  ('TrainingModels',        'fal_ai_request_id',          'character varying(255)', false),
  ('TrainingModels',        'fal_output',                 'jsonb', false),
  ('TrainingModels',        'id',                         'integer', true),
  ('TrainingModels',        'is_style',                   'boolean', true),
  ('TrainingModels',        'is_verified',                'boolean', true),
  ('TrainingModels',        'name',                       'character varying(255)', true),
  ('TrainingModels',        'pid',                        'uuid', true),
  ('TrainingModels',        's3_key',                     'character varying(255)', true),
  ('TrainingModels',        'sex',                        'sex', true),
  ('TrainingModels',        'steps',                      'integer', true),
  ('TrainingModels',        'tensor_path',                'text', false),
  ('TrainingModels',        'thumbnail',                  'text', false),
  ('TrainingModels',        'training_images',            'jsonb', false),
  ('TrainingModels',        'training_status',            'status', true),
  ('TrainingModels',        'trigger_word',               'character varying(255)', true),
  ('TrainingModels',        'updated_at',                 'timestamp with time zone', true),
  ('TrainingModels',        'user_id',                    'integer', true),
  ('Transactions',          'created_at',                 'timestamp with time zone', true),
  ('Transactions',          'credit_amount',              'integer', true),
  ('Transactions',          'currency',                   'character varying(16)', true),
  ('Transactions',          'id',                         'integer', true),
  ('Transactions',          'model_amount',               'integer', true),
  ('Transactions',          'payment_amount',             'bigint', true),
  ('Transactions',          'payment_id',                 'character varying(255)', true),
  ('Transactions',          'pid',                        'uuid', true),
  ('Transactions',          'plan_id',                    'integer', true),
  ('Transactions',          'status',                     'status', true),
  ('Transactions',          'updated_at',                 'timestamp with time zone', true),
  ('Transactions',          'user_id',                    'integer', true),
  ('UserCredits',           'created_at',                 'timestamp with time zone', true),
  ('UserCredits',           'credit_amount',              'integer', true),
  ('UserCredits',           'id',                         'integer', true),
  ('UserCredits',           'model_amount',               'integer', true),
  ('UserCredits',           'pid',                        'uuid', true),
  ('UserCredits',           'updated_at',                 'timestamp with time zone', true),
  ('UserCredits',           'user_id',                    'integer', true),
  ('UserSettings',          'created_at',                 'timestamp with time zone', true),
  ('UserSettings',          'enable_marketing_email',     'boolean', true),
  ('UserSettings',          'enable_notification_email',  'boolean', true),
  ('UserSettings',          'id',                         'integer', true),
  ('UserSettings',          'language',                   'language', true),
  ('UserSettings',          'theme',                      'theme_preference', true),
  ('UserSettings',          'updated_at',                 'timestamp with time zone', true),
  ('UserSettings',          'user_id',                    'integer', true),
  ('Users',                 'account',                    'account', true),
  ('Users',                 'api_key',                    'character varying(255)', true),
  ('Users',                 'email',                      'character varying(255)', true),
  ('Users',                 'email_verification_sent_at', 'timestamp with time zone', false),
  ('Users',                 'email_verification_token',   'character varying(255)', false),
  ('Users',                 'email_verified_at',          'timestamp with time zone', false),
  ('Users',                 'id',                         'integer', true),
  ('Users',                 'magicLink_expiration',       'timestamp with time zone', false),
  ('Users',                 'magicLink_token',            'character varying(255)', false),
  ('Users',                 'name',                       'character varying(255)', true),
  ('Users',                 'password',                   'character varying(255)', true),
  ('Users',                 'picture',                    'character varying(255)', false),
  ('Users',                 'pid',                        'uuid', true),
  ('Users',                 'reset_sent_at',              'timestamp with time zone', false),
  ('Users',                 'reset_token',                'character varying(255)', false),
  ('Users',                 'role',                       'role', true),
  ('Users',                 'stripe_customer_id',         'character varying(255)', false),
  ('Videos',                'alt',                        'text', true),
  ('Videos',                'aspect_ratio',               'aspect_ratio', true),
  ('Videos',                'created_at',                 'timestamp with time zone', true),
  ('Videos',                'deleted_at',                 'timestamp with time zone', false),
  ('Videos',                'duration',                   'integer', true),
  ('Videos',                'enhance_prompt',             'boolean', true),
  ('Videos',                'fal_ai_request_id',          'character varying(255)', false),
  ('Videos',                'generate_audio',             'boolean', true),
  ('Videos',                'id',                         'integer', true),
  ('Videos',                'is_favorite',                'boolean', true),
  ('Videos',                'negative_prompt',            'text', false),
  ('Videos',                'pid',                        'uuid', true),
  ('Videos',                'seed',                       'integer', false),
  ('Videos',                'status',                     'status', true),
  ('Videos',                'sys_prompt',                 'text', true),
  ('Videos',                'thumbnail_s3_key',           'character varying(255)', true),
  ('Videos',                'title',                      'text', true),
  ('Videos',                'updated_at',                 'timestamp with time zone', true),
  ('Videos',                'user_id',                    'integer', true),
  ('Videos',                'user_prompt',                'text', true),
  ('Videos',                'video_cost',                 'integer', true),
  ('Videos',                'video_s3_key',               'character varying(255)', true),
  ('Videos',                'video_url_fal',              'text', false),
  ('handled_fal_events',    'processed_at',               'timestamp(3) without time zone', true),
  ('handled_fal_events',    'request_id',                 'text', true),
  ('handled_stripe_events', 'processed_at',               'timestamp(3) without time zone', true),
  ('handled_stripe_events', 'session_id',                 'text', true),
  ('o_auth2_sessions',      'created_at',                 'timestamp(3) without time zone', true),
  ('o_auth2_sessions',      'expires_at',                 'timestamp with time zone', true),
  ('o_auth2_sessions',      'id',                         'integer', true),
  ('o_auth2_sessions',      'session_id',                 'character varying(255)', true),
  ('o_auth2_sessions',      'updated_at',                 'timestamp(3) without time zone', true),
  ('o_auth2_sessions',      'user_id',                    'integer', true)
),
expected_enums (typ, labels) AS (VALUES
  ('account', ARRAY['Website', 'Google', 'Github']),
  ('aspect_ratio', ARRAY['Widescreen', 'Portrait', 'Square']),
  ('based_on', ARRAY['RealPerson', 'CreateInfluencerAI']),
  ('emotion', ARRAY['Neutral', 'Anger', 'Disgust', 'Fear', 'Happy', 'Sad', 'Surprise']),
  ('ethnicity', ARRAY['White', 'Black', 'Pacific', 'Hispanic', 'Asian', 'SouthEastAsian', 'SouthAsian', 'MiddleEastern']),
  ('eye_color', ARRAY['Brown', 'Blue', 'Green', 'Grey', 'Hazel', 'Red']),
  ('feature_status', ARRAY['Suggested', 'Planned', 'In_progress', 'Completed', 'Rejected']),
  ('image_format', ARRAY['png', 'jpg', 'zip']),
  ('image_size', ARRAY['Square', 'SquareHD', 'Portrait43', 'Portrait169', 'Landscape43', 'Landscape169']),
  ('language', ARRAY['English', 'Spanish', 'German', 'Italian', 'Dutch']),
  ('notification', ARRAY['Message', 'System_update', 'Promotion']),
  ('plan_category', ARRAY['Main', 'Sub']),
  ('plan_names', ARRAY['Basic', 'Premium', 'Max', 'BasicPlus', 'PremiumPlus', 'MaxPlus']),
  ('role', ARRAY['Admin', 'User']),
  ('sex', ARRAY['Male', 'Female']),
  ('status', ARRAY['Pending', 'Processing', 'Training', 'Completed', 'Failed', 'Cancelled']),
  ('theme_preference', ARRAY['Light', 'Dark', 'System'])
),
-- Unique indexes the migrations create on their own when missing; the
-- other unique keys only come with a new table.
unique_indexes (tbl, idx, cols) AS (VALUES
  ('Plans_translations', 'Plans_translations_plan_id_language_key', ARRAY['plan_id', 'language']),
  ('Packs_translations', 'Packs_translations_pack_id_language_key', ARRAY['pack_id', 'language']),
  ('Images', 'Images_fal_ai_request_id_key', ARRAY['fal_ai_request_id']),
  ('Videos', 'Videos_fal_ai_request_id_key', ARRAY['fal_ai_request_id']),
  ('FeatureVote', 'FeatureVote_user_id_feature_request_id_key', ARRAY['user_id', 'feature_request_id'])
),

-- What the database has. Queries on tables that may not exist go through
-- query_to_xml, so a missing table cannot make the script fail.
has_seaql AS (SELECT to_regclass('seaql_migrations') IS NOT NULL AS yes),
recorded AS (
  SELECT v::text AS version
  FROM has_seaql,
       unnest(CASE WHEN has_seaql.yes THEN
         xpath('/table/row/version/text()',
               query_to_xml('SELECT version FROM seaql_migrations', false, false, ''))
       END) AS v
),
actual_columns AS (
  SELECT c.relname::text AS tbl,
         a.attname::text AS col,
         -- Prisma wrote timestamptz(6), the same type as timestamptz.
         replace(format_type(a.atttypid, a.atttypmod), 'timestamp(6)', 'timestamp') AS typ,
         a.attnotnull AS not_null,
         a.atthasdef AS has_default
  FROM pg_attribute a
  JOIN pg_class c ON c.oid = a.attrelid
  JOIN pg_namespace n ON n.oid = c.relnamespace
  WHERE n.nspname = current_schema() AND c.relkind IN ('r', 'p')
    AND a.attnum > 0 AND NOT a.attisdropped
),
existing_tables AS (
  SELECT DISTINCT e.tbl FROM expected_columns e
  WHERE EXISTS (SELECT 1 FROM actual_columns a WHERE a.tbl = e.tbl)
),
actual_enums AS (
  SELECT t.typname::text AS typ, array_agg(e.enumlabel::text) AS labels
  FROM pg_type t
  JOIN pg_namespace n ON n.oid = t.typnamespace
  JOIN pg_enum e ON e.enumtypid = t.oid
  WHERE n.nspname = current_schema()
  GROUP BY t.typname
),
unique_checks AS (
  SELECT u.idx, u.cols, d.index_exists, d.columns_exist,
         (xpath('/table/row/n/text()', d.x))[1]::text::bigint AS duplicates,
         (xpath('/table/row/sample/text()', d.x))[1]::text AS sample
  FROM unique_indexes u
  JOIN existing_tables t ON t.tbl = u.tbl
  CROSS JOIN LATERAL (
    SELECT to_regclass(format('%I', u.idx)) IS NOT NULL AS index_exists,
           NOT EXISTS (SELECT 1 FROM unnest(u.cols) c
                       WHERE NOT EXISTS (SELECT 1 FROM actual_columns a
                                         WHERE a.tbl = u.tbl AND a.col = c)) AS columns_exist
  ) s
  CROSS JOIN LATERAL (
    SELECT s.index_exists, s.columns_exist,
           CASE WHEN NOT s.index_exists AND s.columns_exist THEN query_to_xml(format(
             $q$SELECT count(*) AS n, left(string_agg(v, '; ' ORDER BY rn) FILTER (WHERE rn <= 5), 300) AS sample
                FROM (SELECT concat_ws(', ', %2$s) || ' (' || count(*) || ' rows)' AS v,
                             row_number() OVER (ORDER BY count(*) DESC) AS rn
                      FROM %1$I WHERE %3$s GROUP BY %2$s HAVING count(*) > 1) d$q$,
             u.tbl,
             (SELECT string_agg(format('%I', c), ', ') FROM unnest(u.cols) c),
             (SELECT string_agg(format('%I IS NOT NULL', c), ' AND ') FROM unnest(u.cols) c)),
             false, false, '')
           END AS x
  ) d
),

column_findings (status, item, detail) AS (
  SELECT 'FAIL', e.tbl || '.' || e.col,
         CASE WHEN a.col IS NULL
              THEN 'missing (expected ' || e.typ || CASE WHEN e.not_null THEN ' not null' ELSE '' END || ')'
              ELSE 'is ' || a.typ || CASE WHEN a.not_null THEN ' not null' ELSE ' nullable' END
                   || ', expected ' || e.typ || CASE WHEN e.not_null THEN ' not null' ELSE ' nullable' END
         END
  FROM expected_columns e
  JOIN existing_tables t ON t.tbl = e.tbl
  LEFT JOIN actual_columns a ON a.tbl = e.tbl AND a.col = e.col
  WHERE a.col IS NULL OR a.typ <> e.typ OR a.not_null <> e.not_null
  UNION ALL
  SELECT CASE WHEN a.not_null AND NOT a.has_default THEN 'FAIL' ELSE 'WARN' END,
         a.tbl || '.' || a.col,
         'not in the migrations (' || a.typ
         || CASE WHEN a.not_null AND NOT a.has_default
                 THEN ' not null, no default: the app''s inserts would fail)' ELSE ')' END
  FROM actual_columns a
  JOIN existing_tables t ON t.tbl = a.tbl
  WHERE NOT EXISTS (SELECT 1 FROM expected_columns e WHERE e.tbl = a.tbl AND e.col = a.col)
),
enum_findings (status, item, detail) AS (
  SELECT 'FAIL', 'enum ' || e.typ,
         'missing values: ' || array_to_string(ARRAY(SELECT unnest(e.labels) EXCEPT SELECT unnest(a.labels)), ', ')
  FROM expected_enums e
  JOIN actual_enums a ON a.typ = e.typ
  WHERE NOT e.labels <@ a.labels
),

results (status, item, detail) AS (
  -- 1. migrations
  SELECT 'FAIL', 'migrations',
         'recorded but not in the code, so db migrate refuses to run: '
         || string_agg(version, ', ' ORDER BY version)
  FROM recorded
  WHERE version NOT IN (SELECT version FROM known_migrations)
  HAVING count(*) > 0
  UNION ALL
  SELECT 'INFO', 'migrations',
         (SELECT count(*) FROM known_migrations WHERE version NOT IN (SELECT version FROM recorded))
         || ' of ' || (SELECT count(*) FROM known_migrations) || ' run at deploy'
         || CASE WHEN NOT has_seaql.yes THEN ' (no seaql_migrations table yet)'
                 ELSE ' (' || (SELECT count(*) FROM recorded WHERE version IN (SELECT version FROM known_migrations))
                      || ' already recorded)'
            END
  FROM has_seaql
  -- 2. tables, columns, enum types
  UNION ALL
  SELECT 'INFO', 'tables', 'missing, created at deploy: ' || string_agg(DISTINCT e.tbl, ', ' ORDER BY e.tbl)
  FROM expected_columns e
  WHERE e.tbl NOT IN (SELECT tbl FROM existing_tables)
  HAVING count(*) > 0
  UNION ALL
  SELECT * FROM column_findings
  UNION ALL
  SELECT 'OK', 'columns',
         (SELECT count(*) FROM expected_columns WHERE tbl IN (SELECT tbl FROM existing_tables))
         || ' columns of ' || (SELECT count(*) FROM existing_tables) || ' existing tables as expected'
  WHERE NOT EXISTS (SELECT 1 FROM column_findings)
  UNION ALL
  SELECT 'INFO', 'enum types', 'missing, created at deploy: ' || string_agg(typ, ', ' ORDER BY typ)
  FROM expected_enums
  WHERE typ NOT IN (SELECT typ FROM actual_enums)
  HAVING count(*) > 0
  UNION ALL
  SELECT * FROM enum_findings
  UNION ALL
  SELECT 'OK', 'enum types',
         (SELECT count(*) FROM expected_enums WHERE typ IN (SELECT typ FROM actual_enums))
         || ' existing enum types have all their values'
  WHERE NOT EXISTS (SELECT 1 FROM enum_findings)
  -- 3. unique indexes the migrations add
  UNION ALL
  SELECT CASE WHEN index_exists THEN 'OK' WHEN duplicates > 0 THEN 'FAIL' ELSE 'INFO' END,
         idx,
         CASE WHEN index_exists THEN 'present'
              WHEN duplicates > 0
              THEN duplicates || ' duplicated values block this unique index, created at deploy: ' || sample
              ELSE 'missing, created at deploy; no duplicates'
         END
  FROM unique_checks
  WHERE index_exists OR columns_exist
)

SELECT status, item, detail
FROM (
  SELECT 0 AS ord,
         CASE WHEN EXISTS (SELECT 1 FROM results WHERE status = 'FAIL') THEN 'FAIL' ELSE 'OK' END AS status,
         'VERDICT' AS item,
         CASE WHEN EXISTS (SELECT 1 FROM results WHERE status = 'FAIL')
              THEN 'not ready: fix the FAIL rows first'
              ELSE 'ready to deploy (back the database up first)'
         END AS detail
  UNION ALL
  SELECT CASE status WHEN 'FAIL' THEN 1 WHEN 'WARN' THEN 2 WHEN 'INFO' THEN 3 ELSE 4 END,
         status, item, detail
  FROM results
) r
ORDER BY ord, item;

ROLLBACK;
