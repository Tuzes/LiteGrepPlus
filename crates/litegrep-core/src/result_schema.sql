PRAGMA journal_mode=OFF;
PRAGMA synchronous=OFF;
CREATE TABLE matches (ordinal INTEGER PRIMARY KEY, line_no INTEGER NOT NULL, text TEXT NOT NULL, spans TEXT NOT NULL);
CREATE TABLE checkpoints (line_no INTEGER PRIMARY KEY, byte_offset INTEGER NOT NULL);
CREATE TABLE document_items (line_no INTEGER PRIMARY KEY, location TEXT NOT NULL, text TEXT NOT NULL);
