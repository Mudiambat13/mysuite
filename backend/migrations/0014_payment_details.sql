-- Coordonnées de paiement des employés (compte bancaire ou mobile money), historisées par date d'effet.
CREATE TABLE employee_payment_details (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id      UUID NOT NULL,
    employee_id    UUID NOT NULL,
    method         TEXT NOT NULL CHECK (method IN ('bank','mobile_money','cash')),
    provider       TEXT CHECK (provider IS NULL OR length(provider) BETWEEN 1 AND 80),
    account        TEXT CHECK (account IS NULL OR length(account) BETWEEN 3 AND 40),
    holder_name    TEXT CHECK (holder_name IS NULL OR length(holder_name) BETWEEN 1 AND 120),
    effective_from DATE NOT NULL,
    created_by     UUID,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (employee_id, effective_from),
    FOREIGN KEY (employee_id, tenant_id) REFERENCES employees (id, tenant_id) ON DELETE CASCADE,
    -- Virement et mobile money exigent un compte ; le paiement en espèces n'en a pas.
    CHECK ((method = 'cash') = (account IS NULL))
);
CREATE INDEX employee_payment_details_idx ON employee_payment_details (tenant_id, employee_id, effective_from DESC);
