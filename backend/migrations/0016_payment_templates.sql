-- Modèles d'export / d'import de paiement, par société, versionnés (une nouvelle version ne modifie jamais l'ancienne).
CREATE TABLE payment_templates (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id     UUID NOT NULL REFERENCES tenants (id) ON DELETE CASCADE,
    name          TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    version       INTEGER NOT NULL CHECK (version >= 1),
    direction     TEXT NOT NULL CHECK (direction IN ('export','import')),
    provider_kind TEXT NOT NULL CHECK (provider_kind IN ('bank','mobile_money','generic')),
    provider_name TEXT CHECK (provider_name IS NULL OR length(provider_name) BETWEEN 1 AND 80),
    config        JSONB NOT NULL,
    created_by    UUID,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    archived_at   TIMESTAMPTZ,
    UNIQUE (id, tenant_id),
    UNIQUE (tenant_id, direction, name, version)
);
CREATE INDEX payment_templates_tenant_idx ON payment_templates (tenant_id, direction, name, version DESC);

-- Le contenu d'une version n'est jamais modifié : seul l'archivage est permis.
CREATE FUNCTION protect_payment_template() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'modèle de paiement : suppression interdite, archiver';
    END IF;
    IF NEW.config <> OLD.config OR NEW.name <> OLD.name OR NEW.version <> OLD.version OR NEW.direction <> OLD.direction
       OR NEW.provider_kind <> OLD.provider_kind OR NEW.provider_name IS DISTINCT FROM OLD.provider_name THEN
        RAISE EXCEPTION 'modèle de paiement : version immuable, créer une nouvelle version';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER payment_templates_guard BEFORE UPDATE OR DELETE ON payment_templates
    FOR EACH ROW EXECUTE FUNCTION protect_payment_template();
