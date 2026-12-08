-- Rappels de salaire : période d'origine, date de paiement et montant obligatoires et immuables.
-- Un rappel visant une période déjà validée/clôturée est une régularisation : motif obligatoire, bulletin d'origine jamais modifié.
CREATE TABLE payroll_back_pays (
    id                        UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id                 UUID NOT NULL,
    employee_id               UUID NOT NULL,
    label                     TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 120),
    amount                    NUMERIC(18,4) NOT NULL CHECK (amount > 0),
    origin_from               DATE NOT NULL CHECK (extract(day FROM origin_from) = 1),
    origin_to                 DATE NOT NULL CHECK (extract(day FROM origin_to) = 1),
    payment_date              DATE NOT NULL,
    reason                    TEXT CHECK (reason IS NULL OR length(reason) BETWEEN 5 AND 500),
    regularization_of_run_id  UUID,
    status                    TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','applied','cancelled')),
    created_by                UUID,
    created_at                TIMESTAMPTZ NOT NULL DEFAULT now(),
    approved_by               UUID,
    approved_at               TIMESTAMPTZ,
    applied_run_id            UUID,
    cancelled_by              UUID,
    cancelled_at              TIMESTAMPTZ,
    cancel_reason             TEXT,
    UNIQUE (id, tenant_id),
    FOREIGN KEY (employee_id, tenant_id) REFERENCES employees (id, tenant_id) ON DELETE RESTRICT,
    FOREIGN KEY (regularization_of_run_id, tenant_id) REFERENCES payroll_runs (id, tenant_id) ON DELETE RESTRICT,
    FOREIGN KEY (applied_run_id, tenant_id) REFERENCES payroll_runs (id, tenant_id) ON DELETE RESTRICT,
    CHECK (origin_from <= origin_to),
    CHECK (regularization_of_run_id IS NULL OR reason IS NOT NULL),
    CHECK (approved_by IS NULL OR approved_by IS DISTINCT FROM created_by OR created_by IS NULL)
);
CREATE INDEX payroll_back_pays_pay_idx ON payroll_back_pays (tenant_id, payment_date) WHERE status IN ('pending','approved');
CREATE INDEX payroll_back_pays_emp_idx ON payroll_back_pays (tenant_id, employee_id);

-- Les données du rappel ne changent jamais ; seul le statut évolue (annulation, approbation, application).
CREATE FUNCTION protect_back_pay() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'rappel de salaire : suppression interdite, annuler le rappel';
    END IF;
    IF NEW.employee_id <> OLD.employee_id OR NEW.amount <> OLD.amount OR NEW.origin_from <> OLD.origin_from
       OR NEW.origin_to <> OLD.origin_to OR NEW.payment_date <> OLD.payment_date OR NEW.label <> OLD.label
       OR NEW.reason IS DISTINCT FROM OLD.reason OR NEW.regularization_of_run_id IS DISTINCT FROM OLD.regularization_of_run_id THEN
        RAISE EXCEPTION 'rappel de salaire : données immuables, annuler et recréer';
    END IF;
    IF OLD.status IN ('applied','cancelled') THEN
        RAISE EXCEPTION 'rappel de salaire % : statut final', OLD.status;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER payroll_back_pays_guard BEFORE UPDATE OR DELETE ON payroll_back_pays
    FOR EACH ROW EXECUTE FUNCTION protect_back_pay();
