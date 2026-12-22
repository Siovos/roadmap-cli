-- Statuts `cancelled` (tâche) et `closed` (phase)
--
-- Les colonnes `status` sont des VARCHAR(50) sans contrainte : les deux
-- nouvelles valeurs n'imposent aucune migration de schéma. Seul l'index
-- partiel des échéances doit suivre, sinon une tâche abandonnée avec une date
-- d'échéance continuerait d'y figurer et serait relancée comme en retard.

DROP INDEX IF EXISTS idx_tasks_due;

CREATE INDEX idx_tasks_due ON tasks(due_date)
    WHERE due_date IS NOT NULL AND status NOT IN ('done', 'cancelled');

-- Une tâche abandonnée n'a pas été terminée : la date d'achèvement n'a pas
-- lieu d'être, c'est `closed_at` qui porte la date d'abandon.
UPDATE tasks SET completed_at = NULL WHERE status = 'cancelled';

-- Reste à faire, hors de ce changement : `resolution` et `closed_at` n'ont pas
-- de colonne côté base. Une tâche abandonnée poussée vers le SaaS garde donc
-- son statut, mais pas sa raison. À reprendre quand `push`/`sync` enverront
-- ces deux champs.
