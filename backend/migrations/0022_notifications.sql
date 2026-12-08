-- Notifications dans l'application : une ligne par destinataire et par événement. Le contenu reste générique (jamais
-- de montant, de motif ni de donnée sensible) ; le lien mène à l'écran concerné, qui applique ses propres droits.
CREATE TABLE notifications (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind        TEXT NOT NULL CHECK (length(kind) BETWEEN 1 AND 40),
    title       TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    body        TEXT CHECK (body IS NULL OR length(body) <= 300),
    link        TEXT CHECK (link IS NULL OR link ~ '^/[A-Za-z0-9/_-]*$'),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    read_at     TIMESTAMPTZ
);
CREATE INDEX notifications_user_idx ON notifications (tenant_id, user_id, created_at DESC);
CREATE INDEX notifications_unread_idx ON notifications (tenant_id, user_id) WHERE read_at IS NULL;
