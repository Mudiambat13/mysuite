-- Stockage objet (S3/MinIO) en option : le contenu peut être en base (`content`) ou dans le bucket (`object_key`).
ALTER TABLE employee_documents ADD COLUMN object_key TEXT;
ALTER TABLE employee_documents DROP CONSTRAINT employee_documents_check;
ALTER TABLE employee_documents ADD CONSTRAINT employee_documents_storage_check CHECK (
    (deleted_at IS NULL) = (content IS NOT NULL OR object_key IS NOT NULL)
    AND NOT (content IS NOT NULL AND object_key IS NOT NULL)
);
