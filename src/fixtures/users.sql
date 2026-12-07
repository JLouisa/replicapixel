-- Loco's two starter users, for tests and development (App::seed skips them
-- in production). Rows that already exist are left alone.

INSERT INTO "Users" (id, pid, email, password, api_key, name, account, role) VALUES
  (1, '11111111-1111-1111-1111-111111111111', 'user1@example.com',
   '$argon2id$v=19$m=19456,t=2,p=1$ETQBx4rTgNAZhSaeYZKOZg$eYTdH26CRT6nUJtacLDEboP0li6xUwUF/q5nSlQ8uuc',
   'lo-95ec80d7-cb60-4b70-9b4b-9ef74cb88758', 'user1', 'Website', 'User'),
  (2, '22222222-2222-2222-2222-222222222222', 'user2@example.com',
   '$argon2id$v=19$m=19456,t=2,p=1$ETQBx4rTgNAZhSaeYZKOZg$eYTdH26CRT6nUJtacLDEboP0li6xUwUF/q5nSlQ8uuc',
   'lo-153561ca-fa84-4e1b-813a-c62526d0a77e', 'user2', 'Website', 'User')
ON CONFLICT DO NOTHING;

-- Explicit ids do not move the sequence; the next registered user gets max + 1.
SELECT setval(pg_get_serial_sequence('"Users"', 'id'), (SELECT MAX(id) FROM "Users"));
