INSERT INTO grades (id, stage, number, name_ar, name_en) VALUES
    (1, 'intermediate', 1, 'الأول المتوسط', 'Intermediate 1'),
    (2, 'intermediate', 2, 'الثاني المتوسط', 'Intermediate 2'),
    (3, 'intermediate', 3, 'الثالث المتوسط', 'Intermediate 3'),
    (4, 'preparatory', 1, 'الأول الإعدادي', 'Preparatory 1'),
    (5, 'preparatory', 2, 'الثاني الإعدادي', 'Preparatory 2'),
    (6, 'preparatory', 3, 'الثالث الإعدادي', 'Preparatory 3');

INSERT INTO branches (id, grade_id, kind) VALUES
    (1, 1, 'general'),
    (2, 2, 'general'),
    (3, 3, 'general'),
    (4, 4, 'scientific'),
    (5, 4, 'literary'),
    (6, 5, 'scientific'),
    (7, 5, 'literary'),
    (8, 6, 'scientific'),
    (9, 6, 'literary');
