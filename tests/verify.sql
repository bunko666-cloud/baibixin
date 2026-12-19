-- 白鼻心 baibixin 0.1.0 — PostgreSQL 19.0 功能驗證（全部輸入皆為合成測試資料 synthetic placeholders）
\set ON_ERROR_STOP off
\pset pager off
BEGIN;
SET LOCAL statement_timeout = '30s';
SET LOCAL temp_file_limit = '64MB';

CREATE TEMP TABLE chk(id serial, item text, ok boolean, got text, expected text);
CREATE FUNCTION pg_temp.ck(item text, got text, expected text) RETURNS void LANGUAGE sql AS
$$ INSERT INTO chk(item, ok, got, expected) VALUES (item, got IS NOT DISTINCT FROM expected, got, expected) $$;
CREATE FUNCTION pg_temp.ck_err(item text, stmt text, want_state text) RETURNS void LANGUAGE plpgsql AS $$
DECLARE st text;
BEGIN
  BEGIN
    EXECUTE stmt;
    st := 'no error';
  EXCEPTION WHEN OTHERS THEN
    st := SQLSTATE;
  END;
  INSERT INTO chk(item, ok, got, expected) VALUES (item, st = want_state, st, want_state);
END $$;

\echo === T01 安裝與版本
SELECT extname, extversion FROM pg_extension WHERE extname = 'baibixin';
SELECT version();

\echo === T02 pg_proc catalog（15 支，IMMUTABLE + PARALLEL SAFE）
SELECT p.proname, pg_get_function_identity_arguments(p.oid) AS args, p.provolatile, p.proparallel, p.proisstrict
FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
WHERE p.proname LIKE 'baibixin\_%' ORDER BY p.proname;
SELECT pg_temp.ck('T02 function count = 15', count(*)::text, '15') FROM pg_proc WHERE proname LIKE 'baibixin\_%';
SELECT pg_temp.ck('T02 all IMMUTABLE', count(*)::text, '15') FROM pg_proc WHERE proname LIKE 'baibixin\_%' AND provolatile = 'i';
SELECT pg_temp.ck('T02 all PARALLEL SAFE', count(*)::text, '15') FROM pg_proc WHERE proname LIKE 'baibixin\_%' AND proparallel = 's';
SELECT pg_temp.ck('T02 no fake_tw_id', count(*)::text, '0') FROM pg_proc WHERE proname = 'baibixin_fake_tw_id';

\echo === T03 身分證／居留證格式遮罩（合成字串）
SELECT baibixin_mask_tw_id('A100000000') AS id_synth, baibixin_mask_tw_id(' a100000000 ') AS trimmed_lower,
       baibixin_mask_tw_id('AB00000000') AS old_arc_pattern, baibixin_mask_tw_id('A800000000') AS new_arc_pattern,
       baibixin_mask_tw_id('') AS empty, baibixin_mask_tw_id('12345') AS fallback, baibixin_mask_tw_id(NULL) AS null_in;
SELECT pg_temp.ck('T03 id', baibixin_mask_tw_id('A100000000'), 'A1******00');
SELECT pg_temp.ck('T03 id trim/upper', baibixin_mask_tw_id(' a100000000 '), 'A1******00');
SELECT pg_temp.ck('T03 old ARC pattern', baibixin_mask_tw_id('AB00000000'), 'AB******00');
SELECT pg_temp.ck('T03 new ARC pattern', baibixin_mask_tw_id('A800000000'), 'A8******00');
SELECT pg_temp.ck('T03 empty', baibixin_mask_tw_id(''), '');
SELECT pg_temp.ck('T03 fallback >4', baibixin_mask_tw_id('12345'), '***45');
SELECT pg_temp.ck('T03 fallback <=4', baibixin_mask_tw_id('1234'), '****');
SELECT pg_temp.ck('T03 NULL', baibixin_mask_tw_id(NULL), NULL);

\echo === T04 姓名遮罩（含複姓）
SELECT v AS input, baibixin_mask_tw_name(v) AS masked FROM unnest(ARRAY['王明','張小明','歐陽修','歐陽小明','司徒小明','范姜志明','張簡美惠','諸葛孔明','陳美玲玲','王','John Smith','Mary-Jane Watson','']) v;
SELECT pg_temp.ck('T04 2-char', baibixin_mask_tw_name('王明'), '王○');
SELECT pg_temp.ck('T04 3-char', baibixin_mask_tw_name('張小明'), '張○明');
SELECT pg_temp.ck('T04 歐陽修', baibixin_mask_tw_name('歐陽修'), '歐陽○');
SELECT pg_temp.ck('T04 歐陽小明', baibixin_mask_tw_name('歐陽小明'), '歐陽○明');
SELECT pg_temp.ck('T04 司徒小明', baibixin_mask_tw_name('司徒小明'), '司徒○明');
SELECT pg_temp.ck('T04 范姜志明', baibixin_mask_tw_name('范姜志明'), '范姜○明');
SELECT pg_temp.ck('T04 張簡美惠', baibixin_mask_tw_name('張簡美惠'), '張簡○惠');
SELECT pg_temp.ck('T04 諸葛孔明', baibixin_mask_tw_name('諸葛孔明'), '諸葛○明');
SELECT pg_temp.ck('T04 4-char single surname', baibixin_mask_tw_name('陳美玲玲'), '陳○○玲');
SELECT pg_temp.ck('T04 1-char', baibixin_mask_tw_name('王'), '○');
SELECT pg_temp.ck('T04 English', baibixin_mask_tw_name('John Smith'), 'J*** S****');
SELECT pg_temp.ck('T04 English hyphen', baibixin_mask_tw_name('Mary-Jane Watson'), 'M***-J*** W*****');
SELECT pg_temp.ck('T04 empty', baibixin_mask_tw_name(''), '');
SELECT pg_temp.ck('T04 NULL', baibixin_mask_tw_name(NULL), NULL);

\echo === T05 電話遮罩
SELECT v AS input, baibixin_mask_tw_phone(v) AS masked FROM unnest(ARRAY['0912-345-678','0912345678','0912 345 678','+886-912-345-678','+886912345678','02-2345-6789','0223456789','04-2234-5678','037-123456','03-9123-4567','０９１２３４５６７８','02-2345-6789#123','']) v;
SELECT pg_temp.ck('T05 mobile hyphen', baibixin_mask_tw_phone('0912-345-678'), '0912-***-678');
SELECT pg_temp.ck('T05 mobile plain', baibixin_mask_tw_phone('0912345678'), '0912***678');
SELECT pg_temp.ck('T05 mobile space', baibixin_mask_tw_phone('0912 345 678'), '0912 *** 678');
SELECT pg_temp.ck('T05 +886 hyphen', baibixin_mask_tw_phone('+886-912-345-678'), '+886-912-***-678');
SELECT pg_temp.ck('T05 +886 plain', baibixin_mask_tw_phone('+886912345678'), '+886912***678');
SELECT pg_temp.ck('T05 02 landline', baibixin_mask_tw_phone('02-2345-6789'), '02-****-6789');
SELECT pg_temp.ck('T05 02 plain', baibixin_mask_tw_phone('0223456789'), '02****6789');
SELECT pg_temp.ck('T05 04 landline', baibixin_mask_tw_phone('04-2234-5678'), '04-****-5678');
SELECT pg_temp.ck('T05 037 landline', baibixin_mask_tw_phone('037-123456'), '037-**3456');
SELECT pg_temp.ck('T05 03 landline', baibixin_mask_tw_phone('03-9123-4567'), '03-****-4567');
SELECT pg_temp.ck('T05 fullwidth digits', baibixin_mask_tw_phone('０９１２３４５６７８'), '０９１２***６７８');
SELECT pg_temp.ck('T05 extension kept', baibixin_mask_tw_phone('02-2345-6789#123'), '02-****-6789#123');
SELECT pg_temp.ck('T05 empty', baibixin_mask_tw_phone(''), '');

\echo === T06 地址三層遮罩
SELECT baibixin_mask_tw_address('台北市大安區忠孝東路四段100號5樓') AS default_district,
       baibixin_mask_tw_address('台北市大安區忠孝東路四段100號5樓', 'city') AS city,
       baibixin_mask_tw_address('台北市大安區忠孝東路四段100號5樓', 'road') AS road;
SELECT pg_temp.ck('T06 default district', baibixin_mask_tw_address('台北市大安區忠孝東路四段100號5樓'), '台北市大安區***');
SELECT pg_temp.ck('T06 city', baibixin_mask_tw_address('台北市大安區忠孝東路四段100號5樓', 'city'), '台北市***');
SELECT pg_temp.ck('T06 road', baibixin_mask_tw_address('台北市大安區忠孝東路四段100號5樓', 'road'), '台北市大安區忠孝東路四段***');
SELECT pg_temp.ck('T06 臺/大道 road', baibixin_mask_tw_address('臺中市西屯區臺灣大道三段99號', 'road'), '臺中市西屯區臺灣大道三段***');
SELECT pg_temp.ck('T06 縣轄市', baibixin_mask_tw_address('彰化縣員林市中山路一段1號', 'district'), '彰化縣員林市***');
SELECT pg_temp.ck('T06 縣轄市 road', baibixin_mask_tw_address('新竹縣竹北市光明六路10號', 'road'), '新竹縣竹北市光明六路***');
SELECT pg_temp.ck('T06 postal code kept', baibixin_mask_tw_address('106台北市大安區復興南路一段1號', 'district'), '106台北市大安區***');
SELECT pg_temp.ck('T06 鄉', baibixin_mask_tw_address('花蓮縣吉安鄉中山路三段1號', 'district'), '花蓮縣吉安鄉***');
SELECT pg_temp.ck('T06 nothing to mask', baibixin_mask_tw_address('台北市', 'district'), '台北市');
SELECT pg_temp.ck('T06 unrecognised -> ***', baibixin_mask_tw_address('某地不知名', 'district'), '***');
SELECT pg_temp.ck('T06 empty', baibixin_mask_tw_address('', 'city'), '');
SELECT pg_temp.ck_err('T06 invalid keep_level 22023', $$SELECT baibixin_mask_tw_address('台北市大安區', 'street')$$, '22023');

\echo === T07 Email／卡號／銀行帳號／車牌／載具／統編
SELECT baibixin_mask_email('someone@example.com') AS email, baibixin_mask_card('4111-1111-1111-1234') AS card,
       baibixin_mask_bank_account('004-1234-5678-9012') AS bank, baibixin_mask_tw_plate('ABC-1234') AS plate,
       baibixin_mask_tw_carrier('/AB12+CD') AS carrier, baibixin_mask_tw_tax_id('12345678') AS tax_id;
SELECT pg_temp.ck('T07 email', baibixin_mask_email('someone@example.com'), 'so***@example.com');
SELECT pg_temp.ck('T07 email short local', baibixin_mask_email('ab@example.com'), 'a***@example.com');
SELECT pg_temp.ck('T07 email no @', baibixin_mask_email('noatsign'), 'no***');
SELECT pg_temp.ck('T07 card hyphen', baibixin_mask_card('4111-1111-1111-1234'), '4111-****-****-1234');
SELECT pg_temp.ck('T07 card space', baibixin_mask_card('4111 1111 1111 1234'), '4111 **** **** 1234');
SELECT pg_temp.ck('T07 card plain', baibixin_mask_card('4111111111111234'), '4111********1234');
SELECT pg_temp.ck('T07 card short', baibixin_mask_card('1234567890'), '******7890');
SELECT pg_temp.ck('T07 bank with code', baibixin_mask_bank_account('004-1234-5678-9012'), '004-****-****-9012');
SELECT pg_temp.ck('T07 bank plain', baibixin_mask_bank_account('12345678901234'), '**********1234');
SELECT pg_temp.ck('T07 plate 3+4', baibixin_mask_tw_plate('ABC-1234'), 'AB*-**34');
SELECT pg_temp.ck('T07 plate 2+4', baibixin_mask_tw_plate('AB-1234'), 'A*-**34');
SELECT pg_temp.ck('T07 plate 4+2', baibixin_mask_tw_plate('1234-AB'), '**34-A*');
SELECT pg_temp.ck('T07 plate lowercase', baibixin_mask_tw_plate('abc-1234'), 'AB*-**34');
SELECT pg_temp.ck('T07 carrier', baibixin_mask_tw_carrier('/AB12+CD'), '/AB***CD');
SELECT pg_temp.ck('T07 carrier lowercase', baibixin_mask_tw_carrier('/ab12+cd'), '/AB***CD');
SELECT pg_temp.ck('T07 tax id', baibixin_mask_tw_tax_id('12345678'), '12****78');
SELECT pg_temp.ck('T07 tax id fallback', baibixin_mask_tw_tax_id('1234567'), '*****67');

\echo === T08 確定性假名 vs pgcrypto hmac
SELECT baibixin_pseudonym('SYNTH-0001', 'demo-key') AS p1, baibixin_pseudonym('SYNTH-0001', 'demo-key', 'X_') AS custom_prefix;
SELECT pg_temp.ck('T08 RFC 4231 case 2 vector', baibixin_pseudonym('what do ya want for nothing?', 'Jefe'), 'PSEUDO_5bdcc146bf60754e');
SELECT pg_temp.ck('T08 = pgcrypto hmac', baibixin_pseudonym('SYNTH-0001', 'demo-key'),
  'PSEUDO_' || substr(encode(hmac('SYNTH-0001', 'demo-key', 'sha256'), 'hex'), 1, 16));
SELECT pg_temp.ck('T08 = pgcrypto hmac (UTF-8)', baibixin_pseudonym('合成客戶甲', '金鑰'),
  'PSEUDO_' || substr(encode(hmac('合成客戶甲', '金鑰', 'sha256'), 'hex'), 1, 16));
SELECT pg_temp.ck('T08 deterministic', baibixin_pseudonym('SYNTH-0001', 'demo-key'), baibixin_pseudonym('SYNTH-0001', 'demo-key'));
SELECT pg_temp.ck('T08 different key differs', (baibixin_pseudonym('SYNTH-0001', 'demo-key') <> baibixin_pseudonym('SYNTH-0001', 'other-key'))::text, 'true');
SELECT pg_temp.ck('T08 NULL', baibixin_pseudonym(NULL, 'demo-key'), NULL);
SELECT pg_temp.ck_err('T08 empty key 22023', $$SELECT baibixin_pseudonym('SYNTH-0001', '')$$, '22023');

-- 跨表 JOIN：同一合成代碼在兩張表得到同一假名
CREATE TEMP TABLE t_orders(cust text, amount int);
CREATE TEMP TABLE t_claims(cust text, kind text);
INSERT INTO t_orders VALUES ('SYNTH-0001', 100), ('SYNTH-0002', 200), ('SYNTH-0001', 50);
INSERT INTO t_claims VALUES ('SYNTH-0002', 'A'), ('SYNTH-0001', 'B');
SELECT o.p AS pseudo, sum(o.amount) AS total, count(c.p) AS claims
FROM (SELECT baibixin_pseudonym(cust, 'demo-key') p, amount FROM t_orders) o
LEFT JOIN (SELECT baibixin_pseudonym(cust, 'demo-key') p FROM t_claims) c USING (p)
GROUP BY o.p ORDER BY o.p;
SELECT pg_temp.ck('T08 cross-table JOIN groups', count(*)::text, '2') FROM (
  SELECT o.p FROM (SELECT baibixin_pseudonym(cust, 'demo-key') p FROM t_orders) o
  JOIN (SELECT baibixin_pseudonym(cust, 'demo-key') p FROM t_claims) c USING (p) GROUP BY o.p) z;

\echo === T09 日期泛化
SELECT g, baibixin_generalize_date(DATE '2026-12-19', g) FROM unnest(ARRAY['month','quarter','year','decade']) g;
SELECT pg_temp.ck('T09 default month', baibixin_generalize_date(DATE '2026-12-19')::text, '2026-12-01');
SELECT pg_temp.ck('T09 quarter', baibixin_generalize_date(DATE '2026-12-19', 'quarter')::text, '2026-10-01');
SELECT pg_temp.ck('T09 quarter Q1', baibixin_generalize_date(DATE '2026-03-31', 'quarter')::text, '2026-01-01');
SELECT pg_temp.ck('T09 year', baibixin_generalize_date(DATE '2026-12-19', 'year')::text, '2026-01-01');
SELECT pg_temp.ck('T09 decade', baibixin_generalize_date(DATE '2026-12-19', 'decade')::text, '2020-01-01');
SELECT pg_temp.ck('T09 infinity unchanged', baibixin_generalize_date('infinity'::date, 'year')::text, 'infinity');
SELECT pg_temp.ck('T09 NULL', baibixin_generalize_date(NULL)::text, NULL);
SELECT pg_temp.ck_err('T09 invalid granularity 22023', $$SELECT baibixin_generalize_date(DATE '2026-12-19', 'week')$$, '22023');

\echo === T10 數值分桶與確定性加噪
SELECT v, baibixin_generalize_num(v, 10000) FROM unnest(ARRAY[65432.0, 70000.0, 0.0, -1500.0]) v;
SELECT pg_temp.ck('T10 bucket', baibixin_generalize_num(65432, 10000), '[60000,70000)');
SELECT pg_temp.ck('T10 bucket boundary', baibixin_generalize_num(70000, 10000), '[70000,80000)');
SELECT pg_temp.ck('T10 bucket negative', baibixin_generalize_num(-1500, 1000), '[-2000,-1000)');
SELECT pg_temp.ck('T10 bucket fractional', baibixin_generalize_num(1.3, 0.5), '[1,1.5)');
SELECT pg_temp.ck_err('T10 bucket_size 0 -> 22023', $$SELECT baibixin_generalize_num(1, 0)$$, '22023');
SELECT pg_temp.ck_err('T10 bucket_size negative -> 22023', $$SELECT baibixin_generalize_num(1, -5)$$, '22023');
SELECT pg_temp.ck_err('T10 bucket_size NaN -> 22023', $$SELECT baibixin_generalize_num(1, 'NaN')$$, '22023');
SELECT r AS record_id, baibixin_noise_num(50000, 1000, 'demo-key', r) AS noised,
       round((baibixin_noise_num(50000, 1000, 'demo-key', r) - 50000)::numeric, 4) AS delta
FROM unnest(ARRAY['R1','R2','R3']) r;
SELECT pg_temp.ck('T10 noise reproducible', baibixin_noise_num(50000, 1000, 'demo-key', 'R1')::text, baibixin_noise_num(50000, 1000, 'demo-key', 'R1')::text);
SELECT pg_temp.ck('T10 noise within [-scale, scale]', bool_and(abs(baibixin_noise_num(50000, 1000, 'demo-key', 'R' || g) - 50000) <= 1000)::text, 'true') FROM generate_series(1, 200) g;
SELECT pg_temp.ck('T10 noise differs across records', (count(DISTINCT baibixin_noise_num(50000, 1000, 'demo-key', 'R' || g)) > 190)::text, 'true') FROM generate_series(1, 200) g;
SELECT pg_temp.ck('T10 scale 0 -> unchanged', baibixin_noise_num(50000, 0, 'demo-key', 'R1')::text, '50000');
SELECT pg_temp.ck_err('T10 negative scale -> 22023', $$SELECT baibixin_noise_num(1, -1, 'k', 'R1')$$, '22023');
SELECT pg_temp.ck_err('T10 empty key -> 22023', $$SELECT baibixin_noise_num(1, 1, '', 'R1')$$, '22023');

\echo === T11 JSONB 規則驅動批次脫敏
\set doc '{"name":"歐陽小明","phone":"0912-345-678","id":"SYNTH-0001","address":"台北市大安區忠孝東路四段100號","drop_me":"secret","other":42,"contacts":[{"name":"張小明","email":"ming@example.com","note":{"phone":"02-2345-6789"}},{"name":"范姜志明"}],"tags":["a","b"],"salary":65432}'
\set rules '{"name":"tw_name","phone":"tw_phone","id":"pseudonym","address":"tw_address:road","drop_me":"redact","email":"email","salary":"generalize_num:10000"}'
SELECT jsonb_pretty(baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key')) AS masked_doc;
SELECT pg_temp.ck('T11 name', baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key') ->> 'name', '歐陽○明');
SELECT pg_temp.ck('T11 phone', baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key') ->> 'phone', '0912-***-678');
SELECT pg_temp.ck('T11 id pseudonym = direct call', baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key') ->> 'id', baibixin_pseudonym('SYNTH-0001', 'demo-key'));
SELECT pg_temp.ck('T11 address road', baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key') ->> 'address', '台北市大安區忠孝東路四段***');
SELECT pg_temp.ck('T11 redact', baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key') ->> 'drop_me', '***');
SELECT pg_temp.ck('T11 untouched key', baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key') ->> 'other', '42');
SELECT pg_temp.ck('T11 numeric salary generalized', baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key') ->> 'salary', '[60000,70000)');
SELECT pg_temp.ck('T11 array element name', baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key') #>> '{contacts,0,name}', '張○明');
SELECT pg_temp.ck('T11 array element email', baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key') #>> '{contacts,0,email}', 'mi***@example.com');
SELECT pg_temp.ck('T11 nested note phone', baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key') #>> '{contacts,0,note,phone}', '02-****-6789');
SELECT pg_temp.ck('T11 array element compound surname', baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key') #>> '{contacts,1,name}', '范姜○明');
SELECT pg_temp.ck('T11 untouched array', (baibixin_mask_jsonb(:'doc'::jsonb, :'rules'::jsonb, 'demo-key') -> 'tags')::text, '["a", "b"]');
SELECT pg_temp.ck('T11 2-arg call (secret_key default NULL) without pseudonym rule',
  baibixin_mask_jsonb('{"name":"王明"}', '{"name":"tw_name"}')::text, '{"name": "王○"}');
SELECT pg_temp.ck('T11 top-level array', baibixin_mask_jsonb('[{"name":"王明"},{"name":"范姜志明"}]', '{"name":"tw_name"}')::text, '[{"name": "王○"}, {"name": "范姜○明"}]');
SELECT pg_temp.ck('T11 null value stays null', baibixin_mask_jsonb('{"name":null}', '{"name":"tw_name"}')::text, '{"name": null}');
SELECT pg_temp.ck('T11 NULL doc', baibixin_mask_jsonb(NULL, '{"name":"tw_name"}')::text, NULL);
SELECT pg_temp.ck('T11 redact container', baibixin_mask_jsonb('{"contacts":{"name":"張小明"}}', '{"contacts":"redact"}')::text, '{"contacts": "***"}');
SELECT pg_temp.ck_err('T11 pseudonym without key -> 22023', $$SELECT baibixin_mask_jsonb('{"id":"SYNTH-0001"}', '{"id":"pseudonym"}')$$, '22023');
SELECT pg_temp.ck_err('T11 unknown rule -> 22023', $$SELECT baibixin_mask_jsonb('{"name":"王明"}', '{"name":"no_such_rule"}')$$, '22023');
SELECT pg_temp.ck_err('T11 rules not object -> 22023', $$SELECT baibixin_mask_jsonb('{"name":"王明"}', '[]')$$, '22023');

\echo === T12 VIEW 即時脫敏 + 跨表假名彙總（合成資料）
CREATE TEMP TABLE synth_customers(cid text, name text, tw_id text, phone text, addr text, email text, birth date, salary float8);
INSERT INTO synth_customers VALUES
 ('SYNTH-0001','歐陽小明','A100000000','0912-345-678','台北市大安區忠孝東路四段100號','ming@example.com','1990-05-17',65432),
 ('SYNTH-0002','范姜志明','A200000000','02-2345-6789','臺中市西屯區臺灣大道三段99號','jm@example.com','1985-11-02',72000),
 ('SYNTH-0003','John Smith','AB00000000','+886-912-345-678','花蓮縣吉安鄉中山路三段1號','js@example.com','2001-01-30',48000);
CREATE VIEW synth_customers_masked AS
SELECT baibixin_pseudonym(cid, 'demo-key') AS cust_pseudo,
       baibixin_mask_tw_name(name) AS name,
       baibixin_mask_tw_id(tw_id) AS tw_id,
       baibixin_mask_tw_phone(phone) AS phone,
       baibixin_mask_tw_address(addr) AS addr,
       baibixin_mask_email(email) AS email,
       baibixin_generalize_date(birth, 'decade') AS birth_decade,
       baibixin_generalize_num(salary, 10000) AS salary_bucket
FROM synth_customers;
SELECT * FROM synth_customers_masked ORDER BY cust_pseudo;
SELECT pg_temp.ck('T12 view rows', count(*)::text, '3') FROM synth_customers_masked;
SELECT pg_temp.ck('T12 view no raw phone leaks', count(*)::text, '0') FROM synth_customers_masked WHERE phone NOT LIKE '%*%';

\echo === 結果彙總
SELECT item, CASE WHEN ok THEN 'PASS' ELSE 'FAIL' END AS result, got, expected FROM chk WHERE NOT ok ORDER BY id;
SELECT count(*) AS total, count(*) FILTER (WHERE ok) AS passed, count(*) FILTER (WHERE NOT ok) AS failed FROM chk;
ROLLBACK;
