-- Vértika · Pasarela PlacetoPay (Evertec WebCheckout) multi-copropiedad (recaudo directo por conjunto)

ALTER TABLE copropiedades
    ADD COLUMN IF NOT EXISTS pasarela_activa VARCHAR(24) NOT NULL DEFAULT 'PLACETOPAY',
    ADD COLUMN IF NOT EXISTS placetopay_login VARCHAR(160) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS placetopay_secret_key TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS placetopay_base_url VARCHAR(255) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS placetopay_sandbox BOOLEAN NOT NULL DEFAULT TRUE;

ALTER TABLE intenciones_pago
    ADD COLUMN IF NOT EXISTS pasarela_request_id BIGINT NULL,
    ADD COLUMN IF NOT EXISTS pasarela_process_url TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS pasarela_status VARCHAR(40) NOT NULL DEFAULT '';

CREATE INDEX IF NOT EXISTS idx_intenciones_pago_p2p_req
    ON intenciones_pago (pasarela_request_id)
    WHERE pasarela_request_id IS NOT NULL;
