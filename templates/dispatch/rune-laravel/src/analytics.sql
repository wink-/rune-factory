-- A volume is a traded unit count. Prices are integer minor currency units.
CREATE TABLE grid_bars (
    tenant text NOT NULL, ticker text NOT NULL, day date NOT NULL,
    opening bigint NOT NULL, high bigint NOT NULL, low bigint NOT NULL, closing bigint NOT NULL,
    volume bigint NOT NULL CHECK (volume >= 0),
    PRIMARY KEY (tenant,ticker,day),
    CHECK (low <= least(opening,closing) AND greatest(opening,closing) <= high)
);
ALTER TABLE grid_records ADD COLUMN units_sold bigint NOT NULL DEFAULT 0 CHECK (units_sold >= 0);
ALTER TABLE grid_records ADD COLUMN avg_stock bigint NOT NULL DEFAULT 0 CHECK (avg_stock >= 0);
