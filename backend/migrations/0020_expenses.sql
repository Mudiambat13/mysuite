-- Notes de frais : catégories paramétrables par société (plafond et justificatif facultatifs), notes soumises par les
-- employés, approbation par un responsable ou les RH (jamais par soi-même), puis remboursement enregistré.
CREATE TABLE expense_categories (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id         UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    code              TEXT NOT NULL CHECK (code ~ '^[A-Za-z0-9_]{1,20}$'),
    label             TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 80),
    max_amount        NUMERIC(18,2) CHECK (max_amount IS NULL OR max_amount > 0),
    receipt_required  BOOLEAN NOT NULL DEFAULT FALSE,
    active            BOOLEAN NOT NULL DEFAULT TRUE,
    UNIQUE (tenant_id, code),
    UNIQUE (id, tenant_id)
);

CREATE TABLE expense_claims (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id          UUID NOT NULL,
    employee_id        UUID NOT NULL,
    title              TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 120),
    currency           TEXT NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    total              NUMERIC(18,2) NOT NULL CHECK (total > 0),
    status             TEXT NOT NULL DEFAULT 'submitted' CHECK (status IN ('submitted','approved','rejected','paid','cancelled')),
    created_by         UUID,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_by         UUID,
    decided_at         TIMESTAMPTZ,
    decision_comment   TEXT CHECK (decision_comment IS NULL OR length(decision_comment) <= 500),
    paid_by            UUID,
    paid_at            TIMESTAMPTZ,
    payment_reference  TEXT CHECK (payment_reference IS NULL OR length(payment_reference) <= 120),
    UNIQUE (id, tenant_id),
    FOREIGN KEY (employee_id, tenant_id) REFERENCES employees (id, tenant_id) ON DELETE RESTRICT
);
CREATE INDEX expense_claims_status_idx ON expense_claims (tenant_id, status);
CREATE INDEX expense_claims_employee_idx ON expense_claims (tenant_id, employee_id);

CREATE TABLE expense_lines (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id    UUID NOT NULL,
    claim_id     UUID NOT NULL,
    category_id  UUID NOT NULL,
    spent_on     DATE NOT NULL,
    description  TEXT NOT NULL CHECK (length(description) BETWEEN 1 AND 200),
    amount       NUMERIC(18,2) NOT NULL CHECK (amount > 0),
    receipt_ref  TEXT CHECK (receipt_ref IS NULL OR length(receipt_ref) <= 120),
    FOREIGN KEY (claim_id, tenant_id) REFERENCES expense_claims (id, tenant_id) ON DELETE RESTRICT,
    FOREIGN KEY (category_id, tenant_id) REFERENCES expense_categories (id, tenant_id) ON DELETE RESTRICT
);
CREATE INDEX expense_lines_claim_idx ON expense_lines (claim_id);

-- Les lignes et le montant d'une note ne changent jamais après soumission ; les états finaux sont figés.
CREATE FUNCTION protect_expense_claim() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'note de frais : suppression interdite, annuler';
    END IF;
    IF NEW.employee_id <> OLD.employee_id OR NEW.title <> OLD.title OR NEW.currency <> OLD.currency
       OR NEW.total <> OLD.total THEN
        RAISE EXCEPTION 'note de frais : données immuables';
    END IF;
    IF OLD.status IN ('rejected','paid','cancelled') THEN
        RAISE EXCEPTION 'note de frais % : statut final', OLD.status;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER expense_claims_guard BEFORE UPDATE OR DELETE ON expense_claims
    FOR EACH ROW EXECUTE FUNCTION protect_expense_claim();

CREATE FUNCTION protect_expense_line() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'ligne de note de frais : immuable';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER expense_lines_guard BEFORE UPDATE OR DELETE ON expense_lines
    FOR EACH ROW EXECUTE FUNCTION protect_expense_line();
