-- Local fixtures only. Never invent history in a production projection.
WITH prices AS (
 SELECT tenant,id,i,
   round(cents*(1+0.067*sin((i+ascii(right(id,1))) / 4.7)+0.023*sin(i*2.2)+0.0015*(i-64)))::bigint AS price
 FROM grid_records CROSS JOIN generate_series(0,64) i WHERE dataset='portfolio'
), candles AS (
 SELECT *,lag(price) OVER(PARTITION BY tenant,id ORDER BY i) AS previous FROM prices
)
INSERT INTO grid_bars
SELECT tenant,id,date '2026-06-30'+i,previous,greatest(price,previous)+45+(i*127)%211,
       least(price,previous)-35-(i*71)%149,price,3500+(i*3721+ascii(left(id,1))*1523)%31000
FROM candles WHERE i>0 ON CONFLICT DO NOTHING;
UPDATE grid_records SET units_sold=1+(right(id,5)::int*37)%370,avg_stock=12+(right(id,5)::int*13)%88
WHERE dataset='inventory' AND id ~ '^SKU-[0-9]{5}$' AND avg_stock=0 AND tenant IN ('main','studio');
