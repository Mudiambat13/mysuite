-- Formation : catalogue, sessions, inscriptions (demande, décision, résultat). Aucune règle légale supposée :
-- la durée de validité d'une certification est une donnée du cours, saisie par la société.
CREATE TABLE training_courses (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    code            TEXT NOT NULL CHECK (code ~ '^[A-Za-z0-9_-]{1,30}$'),
    title           TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    description     TEXT CHECK (description IS NULL OR length(description) <= 2000),
    provider        TEXT CHECK (provider IS NULL OR length(provider) <= 200),
    duration_hours  NUMERIC(6,1) CHECK (duration_hours IS NULL OR duration_hours > 0),
    validity_months INTEGER CHECK (validity_months IS NULL OR validity_months BETWEEN 1 AND 240),
    active          BOOLEAN NOT NULL DEFAULT TRUE,
    created_by      UUID,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, code),
    UNIQUE (id, tenant_id)
);

CREATE TABLE training_sessions (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   UUID NOT NULL,
    course_id   UUID NOT NULL,
    starts_on   DATE NOT NULL,
    ends_on     DATE NOT NULL,
    location    TEXT CHECK (location IS NULL OR length(location) <= 200),
    capacity    INTEGER CHECK (capacity IS NULL OR capacity > 0),
    status      TEXT NOT NULL DEFAULT 'scheduled' CHECK (status IN ('scheduled','cancelled')),
    created_by  UUID,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (ends_on >= starts_on),
    UNIQUE (id, tenant_id),
    FOREIGN KEY (course_id, tenant_id) REFERENCES training_courses (id, tenant_id) ON DELETE RESTRICT
);
CREATE INDEX training_sessions_course_idx ON training_sessions (tenant_id, course_id, starts_on);

CREATE TABLE training_enrollments (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id     UUID NOT NULL,
    session_id    UUID NOT NULL,
    employee_id   UUID NOT NULL,
    status        TEXT NOT NULL DEFAULT 'requested'
                  CHECK (status IN ('requested','approved','rejected','cancelled','attended','absent')),
    requested_by  UUID,
    decided_by    UUID,
    decided_at    TIMESTAMPTZ,
    decision_comment TEXT CHECK (decision_comment IS NULL OR length(decision_comment) <= 500),
    completed_on  DATE,
    valid_until   DATE,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (id, tenant_id),
    UNIQUE (session_id, employee_id),
    FOREIGN KEY (session_id, tenant_id) REFERENCES training_sessions (id, tenant_id) ON DELETE RESTRICT,
    FOREIGN KEY (employee_id, tenant_id) REFERENCES employees (id, tenant_id) ON DELETE RESTRICT,
    CHECK (decided_by IS NULL OR decided_by IS DISTINCT FROM requested_by OR requested_by IS NULL)
);
CREATE INDEX training_enrollments_emp_idx ON training_enrollments (tenant_id, employee_id);
CREATE INDEX training_enrollments_valid_idx ON training_enrollments (tenant_id, valid_until) WHERE valid_until IS NOT NULL;

-- Pas de suppression : une inscription passée fait partie de l'historique de formation de la personne.
CREATE FUNCTION forbid_training_delete() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'formation : suppression interdite (annuler ou désactiver)';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER training_courses_nodelete BEFORE DELETE ON training_courses FOR EACH ROW EXECUTE FUNCTION forbid_training_delete();
CREATE TRIGGER training_sessions_nodelete BEFORE DELETE ON training_sessions FOR EACH ROW EXECUTE FUNCTION forbid_training_delete();
CREATE TRIGGER training_enrollments_nodelete BEFORE DELETE ON training_enrollments FOR EACH ROW EXECUTE FUNCTION forbid_training_delete();

-- Un résultat enregistré (présent/absent) ou un refus/une annulation est définitif.
CREATE FUNCTION protect_training_enrollment() RETURNS trigger AS $$
BEGIN
    IF OLD.status IN ('rejected','cancelled','attended','absent') AND NEW.status <> OLD.status THEN
        RAISE EXCEPTION 'inscription : statut % définitif', OLD.status;
    END IF;
    IF NEW.session_id <> OLD.session_id OR NEW.employee_id <> OLD.employee_id THEN
        RAISE EXCEPTION 'inscription : session et employé immuables';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER training_enrollments_protect BEFORE UPDATE ON training_enrollments FOR EACH ROW EXECUTE FUNCTION protect_training_enrollment();
