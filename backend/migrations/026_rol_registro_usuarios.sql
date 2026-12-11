-- Vértika · Rol con el que se autorregistró la cuenta (CONTADOR / ADMINISTRADOR).
-- Permite que un Administrador autogestionado (sin conjunto asignado aún)
-- recupere su rol correcto al iniciar sesión; vacío = comportamiento histórico.

ALTER TABLE usuarios
    ADD COLUMN IF NOT EXISTS rol_registro VARCHAR(20) NOT NULL DEFAULT '';
