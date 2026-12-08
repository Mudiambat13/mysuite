-- Heures supplémentaires saisies par employé, mois et palier ; approuvées par une seconde personne, puis
-- appliquées à une paie. Les paliers et coefficients viennent du jeu de règles (versionné), jamais d'ici.
CREATE TABLE payroll_overtime (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL,
    employee_id     UUID NOT NULL,
    year            INTEGER NOT NULL CHECK (year BETWEEN 2000 AND 2100),
    month           INTEGER NOT NULL CHECK (month BETWEEN 1 AND 12),
    tier            TEXT NOT NULL CHECK (tier ~ '^[A-Za-z0-9_]{1,20}$'),
    hours           NUMERIC(7,2) NOT NULL CHECK (hours > 0 AND hours <= 744),
    note            TEXT CHECK (note IS NULL OR length(note) <= 500),
    status          TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','applied','cancelled')),
    created_by      UUID,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    approved_by     UUID,
    approved_at     TIMESTAMPTZ,
    applied_run_id  UUID,
    cancelled_by    UUID,
    cancelled_at    TIMESTAMPTZ,
    cancel_reason   TEXT,
    UNIQUE (id, tenant_id),
    FOREIGN KEY (employee_id, tenant_id) REFERENCES employees (id, tenant_id) ON DELETE RESTRICT,
    FOREIGN KEY (applied_run_id, tenant_id) REFERENCES payroll_runs (id, tenant_id) ON DELETE RESTRICT,
    CHECK (approved_by IS NULL OR approved_by IS DISTINCT FROM created_by OR created_by IS NULL)
);
CREATE INDEX payroll_overtime_period_idx ON payroll_overtime (tenant_id, year, month) WHERE status IN ('pending','approved');
CREATE INDEX payroll_overtime_emp_idx ON payroll_overtime (tenant_id, employee_id);

CREATE FUNCTION protect_overtime() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'heures supplémentaires : suppression interdite, annuler la saisie';
    END IF;
    IF NEW.employee_id <> OLD.employee_id OR NEW.year <> OLD.year OR NEW.month <> OLD.month
       OR NEW.tier <> OLD.tier OR NEW.hours <> OLD.hours OR NEW.note IS DISTINCT FROM OLD.note THEN
        RAISE EXCEPTION 'heures supplémentaires : données immuables, annuler et recréer';
    END IF;
    IF OLD.status IN ('applied','cancelled') THEN
        RAISE EXCEPTION 'heures supplémentaires % : statut final', OLD.status;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER payroll_overtime_guard BEFORE UPDATE OR DELETE ON payroll_overtime
    FOR EACH ROW EXECUTE FUNCTION protect_overtime();
