-- Independent local tenants. A second invocation leaves all existing versions and edits intact.
WITH sample AS (
SELECT 'portfolio' AS dataset,ticker AS id,company AS label,sector AS category,account AS owner,'' AS stage,qty,cents,base
FROM (VALUES
('ALD','Alder Robotics','Industrial','Growth',125,14255,12100),
('ARC','Arc Research','Technology','Core',83,22057,24701),
('AZR','Azure Labs','Healthcare','Growth',48,32812,29800),
('BRS','Briar Systems','Technology','Core',340,5520,4385),
('CED','Cedar Rail','Industrial','Income',320,9085,9503),
('COR','Coral Energy','Energy','Income',180,5900,3682),
('DUN','Dune Networks','Technology','Core',140,9300,7586),
('FIN','Finch Health','Healthcare','Growth',95,4051,4698),
('FIR','Fir Solar','Energy','Growth',116,7605,7110),
('GLN','Glen Foods','Consumer','Income',240,16802,14055),
('HBR','Harbor Retail','Consumer','Core',260,10289,9800),
('ION','Ion Power','Energy','Core',90,5454,5869),
('JUN','Juniper Cloud','Technology','Growth',110,14357,12110),
('LUM','Lumen Electric','Industrial','Growth',186,9852,8607),
('MNT','Mint Labs','Healthcare','Income',225,5367,5852),
('ORC','Orchid Foods','Consumer','Income',321,4330,4200)
) AS h(ticker,company,sector,account,qty,cents,base)
UNION ALL
SELECT 'inventory','SKU-'||lpad(i::text,5,'0'),(ARRAY['Field notebook','Task chair','Monitor stand','Desk lamp','Travel case','Cable organizer','Desk mat','Writing pad'])[1+i%8]||' '||(1+i/8),
 (ARRAY['Boston','Seattle','Austin'])[1+i%3],'R'||(1+i%20)||' / '||(1+i%6),'',i*11%95,300+i*134%19500,15+i%10 FROM generate_series(0,2499) i
UNION ALL
SELECT 'crm','D-'||(1000+i),(ARRAY['Lena','Sofia','Kai','Mira','Andre','Quinn','Dev','Aya','Noah','Max'])[1+i%10]||' '||
 (ARRAY['Patel','Finch','Archer','Diaz','Nguyen','Marsh','Ward','Ishida','Bell','Song'])[1+i/10%10],
 (ARRAY['Atlas Editions','Willow Studio','Sora Systems','Osprey Health','Fjord Supply','Aster Office'])[1+i%6],
 (ARRAY['Morgan','Alex','Sam'])[1+i/4%3],(ARRAY['Lead','Qualified','Proposal','Won','Lost'])[1+i%5],
 (15+i*13%85),150000+i*73013%4500000,0 FROM generate_series(0,119) i
UNION ALL
SELECT 'ledger','JE-'||(10000+i),
 (ARRAY['Client settlement','Office supplies','Payment received','Service fee','Subscription','Rent adjustment'])[1+i%6],
 (ARRAY['Operating','Receivables','Services','Supplies'])[1+i/2%4],(date '2026-01-01'+i/4)::text,
 CASE WHEN i%5=0 THEN 'Cleared' ELSE 'Open' END,0,(3093+i/2*411%165191)*(1-2*(i%2)),0 FROM generate_series(0,1199) i
UNION ALL
SELECT 'operations','N-'||(100+i),(ARRAY['Checkout','Catalog','Reporting','Events','Gateway','Search','Worker','Identity'])[1+i%8],
 (ARRAY['US East','EU West','US West','AP South'])[1+i/8],'','New',350+(i*431)%2000,i*173%620,41+(i*179)%442 FROM generate_series(0,31) i)
INSERT INTO grid_records(tenant,dataset,id,label,category,owner,stage,qty,cents,base)
SELECT tenant,dataset,id,label,category,owner,stage,qty,cents,base FROM sample CROSS JOIN (VALUES ('main'),('studio')) t(tenant)
ON CONFLICT DO NOTHING;
