use super::{categories::ensure_category_exists, collect_rows, err, Store};
use crate::{
    models::{Category, CategoryItem},
    support::now,
};
use rusqlite::{params, Connection, OptionalExtension};

impl Store {
    pub(crate) fn reorder_categories(
        &self,
        category_ids: Vec<String>,
    ) -> Result<Vec<Category>, String> {
        if category_ids.is_empty() {
            return Err("请提供分类顺序".to_string());
        }

        let mut conn = self.connect()?;
        let tx = conn.transaction().map_err(err)?;
        ensure_unique_ids(&category_ids)?;
        ensure_all_categories_exist(&tx, &category_ids)?;

        let updated_at = now();
        for (index, id) in category_ids.iter().enumerate() {
            tx.execute(
                "UPDATE categories SET sort_order = ?1, updated_at = ?2 WHERE id = ?3",
                params![index as i64, updated_at, id],
            )
            .map_err(err)?;
        }

        let categories = self.list_categories_with_conn(&tx)?;
        tx.commit().map_err(err)?;
        Ok(categories)
    }

    pub(crate) fn reorder_category_items(
        &self,
        category_id: String,
        item_ids: Vec<String>,
    ) -> Result<Vec<CategoryItem>, String> {
        if category_id.trim().is_empty() {
            return Err("请选择分类".to_string());
        }

        let mut conn = self.connect()?;
        let tx = conn.transaction().map_err(err)?;
        ensure_category_exists(&tx, &category_id)?;
        ensure_unique_ids(&item_ids)?;
        ensure_all_category_items_exist(&tx, &category_id, &item_ids)?;

        let mut stmt = tx
            .prepare(
                "SELECT id, is_pinned FROM category_items WHERE category_id = ?1
                 ORDER BY sort_order ASC, julianday(created_at) DESC, id ASC",
            )
            .map_err(err)?;
        let baseline = collect_rows(
            stmt.query_map(params![category_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
            })
            .map_err(err)?,
        )?;
        drop(stmt);
        let pin_by_id: std::collections::HashMap<_, _> = baseline.iter().cloned().collect();
        let mut ordinary_seen = false;
        for id in &item_ids {
            if pin_by_id[id] && ordinary_seen {
                return Err("只能在相同置顶状态的条目之间排序".to_string());
            }
            ordinary_seen |= !pin_by_id[id];
        }
        let mut ordinary = item_ids.iter().filter(|id| !pin_by_id[*id]);
        let pinned: Vec<_> = item_ids.iter().filter(|id| pin_by_id[*id]).collect();
        let pin_ranks: std::collections::HashMap<_, _> = pinned
            .iter()
            .enumerate()
            .map(|(index, id)| ((*id).clone(), (pinned.len() - index) as i64))
            .collect();
        let updated_at = now();
        for (index, (original_id, is_pinned)) in baseline.iter().enumerate() {
            let id = if *is_pinned {
                original_id
            } else {
                ordinary
                    .next()
                    .ok_or_else(|| "无效的分类条目顺序".to_string())?
            };
            tx.execute(
                "UPDATE category_items SET sort_order = ?1, sync_state = 'local', updated_at = ?2, pin_order = ?5 WHERE id = ?3 AND category_id = ?4",
                params![index as i64, updated_at, id, category_id, pin_ranks.get(id)],
            )
            .map_err(err)?;
        }

        let items = self.list_category_items_with_conn(&tx)?;
        tx.commit().map_err(err)?;
        Ok(items)
    }
}

fn ensure_unique_ids(ids: &[String]) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        let id = id.trim();
        if id.is_empty() {
            return Err("排序 ID 不能为空".to_string());
        }
        if !seen.insert(id.to_string()) {
            return Err("排序列表包含重复条目".to_string());
        }
    }
    Ok(())
}

fn ensure_all_categories_exist(conn: &Connection, category_ids: &[String]) -> Result<(), String> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM categories", [], |row| row.get(0))
        .map_err(err)?;
    if count as usize != category_ids.len() {
        return Err("分类顺序需要包含全部分类".to_string());
    }

    for id in category_ids {
        ensure_category_exists(conn, id)?;
    }
    Ok(())
}

fn ensure_all_category_items_exist(
    conn: &Connection,
    category_id: &str,
    item_ids: &[String],
) -> Result<(), String> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM category_items WHERE category_id = ?1",
            params![category_id],
            |row| row.get(0),
        )
        .map_err(err)?;
    if count as usize != item_ids.len() {
        return Err("条目顺序需要包含该分类下的全部条目".to_string());
    }

    for id in item_ids {
        conn.query_row(
            "SELECT id FROM category_items WHERE id = ?1 AND category_id = ?2",
            params![id, category_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(err)?
        .ok_or_else(|| "排序列表包含不属于该分类的条目".to_string())?;
    }
    Ok(())
}
