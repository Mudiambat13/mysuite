-- Recrutement : postes ouverts, candidats, candidatures suivies dans un parcours d'étapes paramétrable par société,
-- historique et évaluations en ajout seul, embauche qui crée la fiche employé. Les données de candidats sont des
-- données personnelles : minimisation, accès réservé aux RH, anonymisation possible (statistiques conservées).
CREATE TABLE recruitment_stages (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id  UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    code       TEXT NOT NULL CHECK (code ~ '^[A-Za-z0-9_]{1,20}$'),
    label      TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 60),
    kind       TEXT NOT NULL CHECK (kind IN ('active','hired','rejected')),
    position   INTEGER NOT NULL DEFAULT 0,
    active     BOOLEAN NOT NULL DEFAULT TRUE,
    UNIQUE (tenant_id, code),
    UNIQUE (id, tenant_id)
);

CREATE TABLE job_openings (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id          UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    title              TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 120),
    description        TEXT CHECK (description IS NULL OR length(description) <= 5000),
    department_id      UUID,
    position_id        UUID,
    headcount          INTEGER NOT NULL DEFAULT 1 CHECK (headcount BETWEEN 1 AND 500),
    status             TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','open','closed','cancelled')),
    created_by         UUID,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    opened_at          TIMESTAMPTZ,
    closed_at          TIMESTAMPTZ,
    UNIQUE (id, tenant_id),
    FOREIGN KEY (department_id, tenant_id) REFERENCES departments (id, tenant_id),
    FOREIGN KEY (position_id, tenant_id) REFERENCES positions (id, tenant_id)
);
CREATE INDEX job_openings_status_idx ON job_openings (tenant_id, status);

CREATE TABLE candidates (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id      UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    first_name     TEXT NOT NULL CHECK (length(first_name) BETWEEN 1 AND 80),
    last_name      TEXT NOT NULL CHECK (length(last_name) BETWEEN 1 AND 80),
    email          TEXT CHECK (email IS NULL OR length(email) <= 200),
    phone          TEXT CHECK (phone IS NULL OR length(phone) <= 40),
    source         TEXT CHECK (source IS NULL OR length(source) <= 80),
    created_by     UUID,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    anonymized_at  TIMESTAMPTZ,
    UNIQUE (id, tenant_id)
);
CREATE UNIQUE INDEX candidates_email_idx ON candidates (tenant_id, lower(email)) WHERE email IS NOT NULL;

CREATE TABLE applications (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id          UUID NOT NULL,
    opening_id         UUID NOT NULL,
    candidate_id       UUID NOT NULL,
    stage_id           UUID NOT NULL,
    rejection_reason   TEXT CHECK (rejection_reason IS NULL OR length(rejection_reason) <= 500),
    hired_employee_id  UUID,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (id, tenant_id),
    UNIQUE (opening_id, candidate_id),
    FOREIGN KEY (opening_id, tenant_id) REFERENCES job_openings (id, tenant_id) ON DELETE RESTRICT,
    FOREIGN KEY (candidate_id, tenant_id) REFERENCES candidates (id, tenant_id) ON DELETE RESTRICT,
    FOREIGN KEY (stage_id, tenant_id) REFERENCES recruitment_stages (id, tenant_id),
    FOREIGN KEY (hired_employee_id, tenant_id) REFERENCES employees (id, tenant_id)
);
CREATE INDEX applications_opening_idx ON applications (tenant_id, opening_id);

-- Historique des changements d'étape et évaluations : ajout seul.
CREATE TABLE application_events (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id      UUID NOT NULL,
    application_id UUID NOT NULL,
    from_stage_id  UUID,
    to_stage_id    UUID NOT NULL,
    note           TEXT CHECK (note IS NULL OR length(note) <= 500),
    by_user        UUID,
    at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (application_id, tenant_id) REFERENCES applications (id, tenant_id) ON DELETE RESTRICT
);
CREATE TABLE application_evaluations (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id      UUID NOT NULL,
    application_id UUID NOT NULL,
    rating         INTEGER NOT NULL CHECK (rating BETWEEN 1 AND 5),
    comment        TEXT CHECK (comment IS NULL OR length(comment) <= 2000),
    by_user        UUID,
    at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (application_id, tenant_id) REFERENCES applications (id, tenant_id) ON DELETE RESTRICT
);
-- Ajout seul ; seule exception : l'anonymisation d'un candidat peut effacer (NULL) les textes libres.
CREATE FUNCTION protect_application_event() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND NEW.note IS NULL
       AND (NEW.id, NEW.tenant_id, NEW.application_id, NEW.from_stage_id, NEW.to_stage_id, NEW.by_user, NEW.at)
           IS NOT DISTINCT FROM (OLD.id, OLD.tenant_id, OLD.application_id, OLD.from_stage_id, OLD.to_stage_id, OLD.by_user, OLD.at) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'historique de candidature : ajout seul';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER application_events_guard BEFORE UPDATE OR DELETE ON application_events
    FOR EACH ROW EXECUTE FUNCTION protect_application_event();

CREATE FUNCTION protect_application_evaluation() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND NEW.comment IS NULL
       AND (NEW.id, NEW.tenant_id, NEW.application_id, NEW.rating, NEW.by_user, NEW.at)
           IS NOT DISTINCT FROM (OLD.id, OLD.tenant_id, OLD.application_id, OLD.rating, OLD.by_user, OLD.at) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'évaluation : ajout seul';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER application_evaluations_guard BEFORE UPDATE OR DELETE ON application_evaluations
    FOR EACH ROW EXECUTE FUNCTION protect_application_evaluation();

-- Une candidature embauchée ou refusée n'est plus déplacée ; un candidat n'est jamais supprimé (anonymisation).
CREATE FUNCTION protect_application() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'candidature : suppression interdite';
    END IF;
    IF NEW.opening_id <> OLD.opening_id OR NEW.candidate_id <> OLD.candidate_id THEN
        RAISE EXCEPTION 'candidature : poste et candidat immuables';
    END IF;
    IF OLD.hired_employee_id IS NOT NULL AND NEW.stage_id <> OLD.stage_id THEN
        RAISE EXCEPTION 'candidature embauchée : étape figée';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER applications_guard BEFORE UPDATE OR DELETE ON applications
    FOR EACH ROW EXECUTE FUNCTION protect_application();
CREATE FUNCTION no_delete_candidate() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'candidat : suppression interdite, anonymiser';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER candidates_no_delete BEFORE DELETE ON candidates
    FOR EACH ROW EXECUTE FUNCTION no_delete_candidate();
