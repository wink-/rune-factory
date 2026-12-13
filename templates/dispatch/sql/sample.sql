-- Explicit demo-only load. Never overwrite an existing manifest.
DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM dispatch_shipments LIMIT 1) THEN
        INSERT INTO dispatch_shipments(id,client,destination,service,status,units,cents)
        SELECT 'SH-' || lpad(i::text,6,'0'),
            (ARRAY['Aster Office','Fjord Supply','Linden & Co.','Nori Works','Studio Nine',
                   'Arc Press','Tempo Retail','Bluebird Co.','Alder Audio','Terra Goods'])[1+i%10],
            (ARRAY['Boston','Montréal','Seattle','Austin','Chicago','Denver','San Diego','Portland','New York'])[1+(i*7+i/11)%9],
            (ARRAY['Ground','Air','Express','Ground'])[1+(i+i/7)%4],
            (ARRAY['In transit','Delivered','Pending','In transit','Delayed','Delivered'])[1+(i+i/13)%6],
            1+((i*2654435761::bigint % 4294967296)>>12)%480,
            3000+(i*2654435761::bigint % 4294967296)%875000
        FROM generate_series(0,999999) AS rows(i);
        UPDATE dispatch_state SET revision=revision+1;
    END IF;
END $$;
ANALYZE dispatch_shipments;
