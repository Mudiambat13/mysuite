-- Avances sur salaire et prêts : montant et échéancier fixés à la saisie (sans intérêt), approbation par une
-- seconde personne, retenues appliquées à la paie du mois de chaque échéance. La limite de retenue éventuelle
-- est un paramètre du jeu de règles (loans.max_share_of_net), jamais codée ici.
CREATE TABLE employee_loans (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id           UUID NOT NULL,
    employee_id         UUID NOT NULL,
    kind                TEXT NOT NULL CHECK (kind IN ('advance','loan')),
    label               TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 120),
    principal           NUMERIC(18,2) NOT NULL CHECK (principal > 0),
    installment_amount  NUMERIC(18,2) NOT NULL CHECK (installment_amount > 0),
    installments        INTEGER NOT NULL CHECK (installments BETWEEN 1 AND 120),
    first_year          INTEGER NOT NULL CHECK (first_year BETWEEN 2000 AND 2100),
    first_month         INTEGER NOT NULL CHECK (first_month BETWEEN 1 AND 12),
    reason              TEXT CHECK (reason IS NULL OR length(reason) <= 500),
    status              TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','cancelled')),
    created_by          UUID,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    approved_by         UUID,
    approved_at         TIMESTAMPTZ,
    cancelled_by        UUID,
    cancelled_at        TIMESTAMPTZ,
    cancel_reason       TEXT,
    UNIQUE (id, tenant_id),
    FOREIGN KEY (employee_id, tenant_id) REFERENCES employees (id, tenant_id) ON DELETE RESTRICT,
    CHECK (installment_amount <= principal),
    CHECK (approved_by IS NULL OR approved_by IS DISTINCT FROM created_by OR created_by IS NULL)
);
CREATE INDEX employee_loans_emp_idx ON employee_loans (tenant_id, employee_id);

CREATE TABLE employee_loan_installments (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL,
    loan_id         UUID NOT NULL,
    seq             INTEGER NOT NULL CHECK (seq >= 1),
    year            INTEGER NOT NULL,
    month           INTEGER NOT NULL CHECK (month BETWEEN 1 AND 12),
    amount          NUMERIC(18,2) NOT NULL CHECK (amount > 0),
    status          TEXT NOT NULL DEFAULT 'scheduled' CHECK (status IN ('scheduled','applied','cancelled')),
    applied_run_id  UUID,
    UNIQUE (id, tenant_id),
    UNIQUE (loan_id, seq),
    FOREIGN KEY (loan_id, tenant_id) REFERENCES employee_loans (id, tenant_id) ON DELETE RESTRICT,
    FOREIGN KEY (applied_run_id, tenant_id) REFERENCES payroll_runs (id, tenant_id) ON DELETE RESTRICT
);
CREATE INDEX employee_loan_installments_period_idx ON employee_loan_installments (tenant_id, year, month) WHERE status = 'scheduled';

CREATE FUNCTION protect_loan() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'avance/prêt : suppression interdite, annuler';
    END IF;
    IF NEW.employee_id <> OLD.employee_id OR NEW.kind <> OLD.kind OR NEW.label <> OLD.label
       OR NEW.principal <> OLD.principal OR NEW.installment_amount <> OLD.installment_amount
       OR NEW.installments <> OLD.installments OR NEW.first_year <> OLD.first_year
       OR NEW.first_month <> OLD.first_month OR NEW.reason IS DISTINCT FROM OLD.reason THEN
        RAISE EXCEPTION 'avance/prêt : données immuables, annuler et recréer';
    END IF;
    IF OLD.status = 'cancelled' THEN
        RAISE EXCEPTION 'avance/prêt annulé : statut final';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER employee_loans_guard BEFORE UPDATE OR DELETE ON employee_loans
    FOR EACH ROW EXECUTE FUNCTION protect_loan();

CREATE FUNCTION protect_loan_installment() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'échéance : suppression interdite';
    END IF;
    IF NEW.loan_id <> OLD.loan_id OR NEW.seq <> OLD.seq OR NEW.year <> OLD.year OR NEW.month <> OLD.month
       OR NEW.amount <> OLD.amount THEN
        RAISE EXCEPTION 'échéance : données immuables';
    END IF;
    IF OLD.status IN ('applied','cancelled') THEN
        RAISE EXCEPTION 'échéance % : statut final', OLD.status;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER employee_loan_installments_guard BEFORE UPDATE OR DELETE ON employee_loan_installments
    FOR EACH ROW EXECUTE FUNCTION protect_loan_installment();
