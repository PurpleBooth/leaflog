-- Leaflog schema migration V24 (Reference readings, D196).
--
-- A role's second binding: the same quantity outside the tent. The
-- binding table gains a scope column so (grow, scope, role) is the
-- key — rebuilt rather than altered because the primary key changes.
-- Snapshots carry the same scope, so a chart reads the tent series
-- and its reference from one table. 'tent' keeps every existing row
-- meaning what it meant.
CREATE TABLE sensor_binding_scoped (
    grow_id    TEXT NOT NULL REFERENCES grow(id) ON DELETE CASCADE,
    scope      TEXT NOT NULL DEFAULT 'tent' CHECK (scope IN ('tent', 'reference')),
    role       TEXT NOT NULL,
    entity_id  TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (grow_id, scope, role)
);

INSERT INTO sensor_binding_scoped (grow_id, scope, role, entity_id, updated_at)
SELECT grow_id, 'tent', role, entity_id, updated_at FROM sensor_binding;

DROP TABLE sensor_binding;
ALTER TABLE sensor_binding_scoped RENAME TO sensor_binding;

ALTER TABLE sensor_snapshot ADD COLUMN scope TEXT NOT NULL DEFAULT 'tent';
