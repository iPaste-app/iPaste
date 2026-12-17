-- Only a keyring reference is kept in SQLite. Disconnected spaces keep their own
-- cursor, in-flight operation IDs and delete markers, never another server's.
CREATE TABLE IF NOT EXISTS cloud_spaces (
  scope TEXT PRIMARY KEY,
  device_id TEXT NOT NULL,
  cursor INTEGER NOT NULL DEFAULT 0,
  pull_first INTEGER NOT NULL DEFAULT 1,
  batch TEXT,
  last_synced_at TEXT
);
-- A crash or locked keyring during key rotation/disconnect must not leave an
-- unreferenced secret forever. Retry removal using the reference only.
CREATE TABLE IF NOT EXISTS cloud_retired_keys (account TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS cloud_binding (
  singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
  scope TEXT REFERENCES cloud_spaces(scope),
  address TEXT NOT NULL DEFAULT '',
  account TEXT,
  workspace TEXT,
  enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0,1)),
  status TEXT NOT NULL DEFAULT 'disconnected',
  error TEXT,
  applying INTEGER NOT NULL DEFAULT 0
);
INSERT OR IGNORE INTO cloud_binding(singleton) VALUES (1);
CREATE TABLE IF NOT EXISTS cloud_versions (
  scope TEXT NOT NULL, entity TEXT NOT NULL, id TEXT NOT NULL,
  revision INTEGER NOT NULL, deleted INTEGER NOT NULL,
  PRIMARY KEY(scope,entity,id)
);
CREATE TABLE IF NOT EXISTS cloud_pending (
  scope TEXT NOT NULL, entity TEXT NOT NULL, id TEXT NOT NULL,
  op TEXT NOT NULL, action TEXT NOT NULL,
  PRIMARY KEY(scope,entity,id)
);
-- While paused, keep recording local changes for the bound space.
-- Local writes enqueue within their own transaction. Remote writes set applying
-- under the same SQLite writer lock, so concurrent local edits are never muted.
CREATE TRIGGER IF NOT EXISTS cloud_category_insert AFTER INSERT ON categories
WHEN NEW.local_only=0 BEGIN
  INSERT INTO cloud_pending SELECT scope,'category',NEW.id,lower(hex(randomblob(16))),'upsert'
    FROM cloud_binding WHERE scope IS NOT NULL AND applying=0
    ON CONFLICT(scope,entity,id) DO UPDATE SET op=excluded.op,action=excluded.action;
END;
CREATE TRIGGER IF NOT EXISTS cloud_category_update AFTER UPDATE OF name,color,sort_order,updated_at ON categories
WHEN NEW.local_only=0 BEGIN
  INSERT INTO cloud_pending SELECT scope,'category',NEW.id,lower(hex(randomblob(16))),'upsert'
    FROM cloud_binding WHERE scope IS NOT NULL AND applying=0
    ON CONFLICT(scope,entity,id) DO UPDATE SET op=excluded.op,action=excluded.action;
END;
CREATE TRIGGER IF NOT EXISTS cloud_category_delete BEFORE DELETE ON categories
WHEN OLD.local_only=0 BEGIN
  INSERT INTO cloud_pending SELECT scope,'category',OLD.id,lower(hex(randomblob(16))),'delete'
    FROM cloud_binding WHERE scope IS NOT NULL AND applying=0
    ON CONFLICT(scope,entity,id) DO UPDATE SET op=excluded.op,action=excluded.action;
  -- The server cascades a category tombstone. Don't send orphan upserts.
  DELETE FROM cloud_pending WHERE scope=(SELECT scope FROM cloud_binding WHERE applying=0)
    AND entity='categoryItem' AND id IN (SELECT id FROM category_items WHERE category_id=OLD.id);
END;
CREATE TRIGGER IF NOT EXISTS cloud_item_insert AFTER INSERT ON category_items
WHEN NEW.clip_type IN ('text','link','color','html') AND (SELECT local_only FROM categories WHERE id=NEW.category_id)=0 BEGIN
  INSERT INTO cloud_pending SELECT scope,'categoryItem',NEW.id,lower(hex(randomblob(16))),'upsert'
    FROM cloud_binding WHERE scope IS NOT NULL AND applying=0
    ON CONFLICT(scope,entity,id) DO UPDATE SET op=excluded.op,action=excluded.action;
END;
CREATE TRIGGER IF NOT EXISTS cloud_item_update AFTER UPDATE OF category_id,clip_type,content_hash,display_name,preview_text,text,sort_order,updated_at,is_pinned,pin_order ON category_items
WHEN NEW.clip_type IN ('text','link','color','html') AND (SELECT local_only FROM categories WHERE id=NEW.category_id)=0 BEGIN
  INSERT INTO cloud_pending SELECT scope,'categoryItem',NEW.id,lower(hex(randomblob(16))),'upsert'
    FROM cloud_binding WHERE scope IS NOT NULL AND applying=0
    ON CONFLICT(scope,entity,id) DO UPDATE SET op=excluded.op,action=excluded.action;
END;
CREATE TRIGGER IF NOT EXISTS cloud_item_delete AFTER DELETE ON category_items
WHEN OLD.clip_type IN ('text','link','color','html') AND (SELECT local_only FROM categories WHERE id=OLD.category_id)=0 BEGIN
  INSERT INTO cloud_pending SELECT scope,'categoryItem',OLD.id,lower(hex(randomblob(16))),'delete'
    FROM cloud_binding WHERE scope IS NOT NULL AND applying=0
    ON CONFLICT(scope,entity,id) DO UPDATE SET op=excluded.op,action=excluded.action;
END;
CREATE UNIQUE INDEX IF NOT EXISTS cloud_operation_id ON cloud_pending(scope,op);
