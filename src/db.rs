use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Serialize, Clone)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub role: String,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct FolderInfo {
    pub id: i64,
    pub path: String,
    pub added_at: String,
    pub file_count: i64,
}

#[derive(Serialize, Clone)]
pub struct FileRecord {
    pub id: i64,
    pub folder_id: i64,
    pub path: String,
    pub filename: String,
    pub extension: String,
    pub size: i64,
    pub modified: i64,
    pub indexed_at: String,
    pub category: String,
    pub is_image: bool,
    pub snippet: String,
}

#[derive(Serialize, Clone)]
pub struct CategoryStat {
    pub category: String,
    pub count: i64,
    pub total_size: i64,
}

#[derive(Serialize, Clone)]
pub struct StorageStats {
    pub total_files: i64,
    pub total_size: i64,
    pub categories: Vec<CategoryStat>,
    pub folders: i64,
}

#[derive(Serialize, Clone)]
pub struct VaultItem {
    pub id: i64,
    pub vault_uid: String,
    pub filename: String,
    pub mime: String,
    pub size: i64,
    pub created_at: String,
    pub has_share: bool,
}

#[derive(Serialize, Clone)]
pub struct SearchHistoryItem {
    pub id: i64,
    pub query: String,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct SavedSearch {
    pub id: i64,
    pub name: String,
    pub query: String,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct AuditEntry {
    pub id: i64,
    pub user_id: Option<i64>,
    pub username: String,
    pub action: String,
    pub target: String,
    pub detail: String,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct DbHealth {
    pub schema_version: String,
    pub journal_mode: String,
    pub foreign_keys: bool,
    pub integrity: String,
    pub fts5: bool,
    pub file_count: i64,
    pub page_count: i64,
    pub freelist_count: i64,
    pub secure_delete: bool,
}

pub struct Db {
    conn: Mutex<Connection>,
    pub data_dir: PathBuf,
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339()
}

impl Db {
    pub fn open() -> Result<Self, String> {
        let data_dir = std::env::var_os("INTELLIFILE_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| dirs::data_local_dir().map(|d| d.join("IntelliFileRust")))
            .ok_or_else(|| "Could not resolve the local data directory".to_string())?;
        std::fs::create_dir_all(&data_dir).map_err(|e| format!("Cannot create data dir: {e}"))?;
        let db_path = data_dir.join("intellifile.db");
        let conn = Connection::open(&db_path).map_err(|e| format!("Cannot open database: {e}"))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             PRAGMA cache_size = -16000;
             PRAGMA temp_store = MEMORY;
             PRAGMA secure_delete = ON;
             PRAGMA trusted_schema = OFF;
             PRAGMA mmap_size = 134217728;",
        )
        .map_err(|e| format!("Cannot configure database: {e}"))?;
        conn.execute_batch(SCHEMA)
            .map_err(|e| format!("Cannot initialize schema: {e}"))?;
        conn.execute(
            "INSERT INTO meta(key,value) VALUES('schema_version','rust-2026.1')
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [],
        )
        .map_err(|e| e.to_string())?;
        let fts_ready: Option<String> = conn
            .query_row("SELECT value FROM meta WHERE key='fts_ready'", [], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        if fts_ready.as_deref() != Some("1") {
            conn.execute("INSERT INTO files_fts(files_fts) VALUES('rebuild')", [])
                .map_err(|e| format!("FTS rebuild failed: {e}"))?;
            conn.execute(
                "INSERT INTO meta(key,value) VALUES('fts_ready','1') ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                [],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(Self {
            conn: Mutex::new(conn),
            data_dir,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn db_health(&self) -> Result<DbHealth, String> {
        let conn = self.lock();
        let get = |sql: &str| -> String {
            conn.query_row(sql, [], |r| r.get(0))
                .unwrap_or_else(|_| "unknown".to_string())
        };
        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let foreign_keys: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let secure_delete: i64 = conn
            .query_row("PRAGMA secure_delete", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let page_count: i64 = conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let freelist_count: i64 = conn
            .query_row("PRAGMA freelist_count", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let fts5 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name='files_fts'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)
            .unwrap_or(false);
        let file_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        Ok(DbHealth {
            schema_version: get("SELECT value FROM meta WHERE key='schema_version'"),
            journal_mode: get("PRAGMA journal_mode"),
            foreign_keys: foreign_keys != 0,
            integrity,
            fts5,
            file_count,
            page_count,
            freelist_count,
            secure_delete: secure_delete != 0,
        })
    }

    pub fn audit(&self, user_id: Option<i64>, action: &str, target: &str, detail: &str) {
        let conn = self.lock();
        let _ = conn.execute(
            "INSERT INTO audit_log(user_id,action,target,detail,created_at) VALUES(?1,?2,?3,?4,?5)",
            params![user_id, action, target, detail, now_iso()],
        );
    }

    pub fn register(
        &self,
        username: &str,
        display_name: &str,
        password_hash: &str,
    ) -> Result<User, String> {
        let conn = self.lock();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let role = if count == 0 { "admin" } else { "user" };
        let created_at = now_iso();
        conn.execute(
            "INSERT INTO users(username,display_name,password_hash,role,created_at) VALUES(?1,?2,?3,?4,?5)",
            params![username, display_name, password_hash, role, created_at],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                "That username is already registered".to_string()
            } else {
                format!("Could not create account: {e}")
            }
        })?;
        let id = conn.last_insert_rowid();
        Ok(User {
            id,
            username: username.to_string(),
            display_name: display_name.to_string(),
            role: role.to_string(),
            created_at,
        })
    }

    pub fn auth_account(&self, username: &str) -> Result<Option<(User, String, i64, Option<String>)>, String> {
        let conn = self.lock();
        conn.query_row(
            "SELECT id,username,display_name,role,created_at,password_hash,failed_attempts,locked_until
             FROM users WHERE username=?1 COLLATE NOCASE",
            params![username],
            |r| {
                Ok((
                    User {
                        id: r.get(0)?,
                        username: r.get(1)?,
                        display_name: r.get(2)?,
                        role: r.get(3)?,
                        created_at: r.get(4)?,
                    },
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, Option<String>>(7)?,
                ))
            },
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn record_login_failure(&self, user_id: i64, failed: i64, locked_until: Option<&str>) -> Result<(), String> {
        let conn = self.lock();
        conn.execute(
            "UPDATE users SET failed_attempts=?1, locked_until=?2 WHERE id=?3",
            params![failed, locked_until, user_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn clear_login_failure(&self, user_id: i64) -> Result<(), String> {
        self.lock()
            .execute(
                "UPDATE users SET failed_attempts=0, locked_until=NULL WHERE id=?1",
                params![user_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn create_session(&self, user_id: i64, token_hash: &str, expires_at: &str) -> Result<(), String> {
        let conn = self.lock();
        let _ = conn.execute("DELETE FROM sessions WHERE expires_at <= ?1", params![now_iso()]);
        conn.execute(
            "INSERT INTO sessions(user_id,token_hash,created_at,expires_at) VALUES(?1,?2,?3,?4)",
            params![user_id, token_hash, now_iso(), expires_at],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn user_by_session(&self, token_hash: &str) -> Result<Option<User>, String> {
        let conn = self.lock();
        conn.query_row(
            "SELECT u.id,u.username,u.display_name,u.role,u.created_at
             FROM sessions s JOIN users u ON u.id=s.user_id
             WHERE s.token_hash=?1 AND s.expires_at > ?2",
            params![token_hash, now_iso()],
            |r| {
                Ok(User {
                    id: r.get(0)?,
                    username: r.get(1)?,
                    display_name: r.get(2)?,
                    role: r.get(3)?,
                    created_at: r.get(4)?,
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn delete_session(&self, token_hash: &str) {
        let _ = self
            .lock()
            .execute("DELETE FROM sessions WHERE token_hash=?1", params![token_hash]);
    }

    pub fn delete_user_sessions(&self, user_id: i64) {
        let _ = self
            .lock()
            .execute("DELETE FROM sessions WHERE user_id=?1", params![user_id]);
    }

    pub fn update_password(&self, user_id: i64, password_hash: &str) -> Result<(), String> {
        self.lock()
            .execute(
                "UPDATE users SET password_hash=?1, failed_attempts=0, locked_until=NULL WHERE id=?2",
                params![password_hash, user_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_users(&self) -> Result<Vec<User>, String> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare("SELECT id,username,display_name,role,created_at FROM users ORDER BY id")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(User {
                    id: r.get(0)?,
                    username: r.get(1)?,
                    display_name: r.get(2)?,
                    role: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn accept_policy(&self, user_id: i64, version: &str) -> Result<(), String> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO privacy_acceptances(user_id,policy_version,accepted_at) VALUES(?1,?2,?3)
             ON CONFLICT(user_id,policy_version) DO UPDATE SET accepted_at=excluded.accepted_at",
            params![user_id, version, now_iso()],
        )
        .map_err(|e| e.to_string())?;
        drop(conn);
        self.audit(Some(user_id), "privacy_accept", version, "");
        Ok(())
    }

    pub fn has_accepted_policy(&self, user_id: i64, version: &str) -> Result<bool, String> {
        let count: i64 = self
            .lock()
            .query_row(
                "SELECT COUNT(*) FROM privacy_acceptances WHERE user_id=?1 AND policy_version=?2",
                params![user_id, version],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(count > 0)
    }

    pub fn privacy_acceptances(&self, user_id: i64) -> Result<Vec<(String, String)>, String> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare("SELECT policy_version,accepted_at FROM privacy_acceptances WHERE user_id=?1 ORDER BY accepted_at DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![user_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn add_folder(&self, path: &str) -> Result<FolderInfo, String> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO folders(path,added_at) VALUES(?1,?2) ON CONFLICT(path) DO NOTHING",
            params![path, now_iso()],
        )
        .map_err(|e| e.to_string())?;
        let (id, added_at): (i64, String) = conn
            .query_row(
                "SELECT id,added_at FROM folders WHERE path=?1",
                params![path],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        Ok(FolderInfo {
            id,
            path: path.to_string(),
            added_at,
            file_count: 0,
        })
    }

    pub fn list_folders(&self) -> Result<Vec<FolderInfo>, String> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT f.id,f.path,f.added_at,(SELECT COUNT(*) FROM files x WHERE x.folder_id=f.id)
                 FROM folders f ORDER BY f.path COLLATE NOCASE",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(FolderInfo {
                    id: r.get(0)?,
                    path: r.get(1)?,
                    added_at: r.get(2)?,
                    file_count: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn folder_by_id(&self, id: i64) -> Result<Option<(i64, String)>, String> {
        self.lock()
            .query_row(
                "SELECT id,path FROM folders WHERE id=?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn remove_folder(&self, id: i64) -> Result<bool, String> {
        let n = self
            .lock()
            .execute("DELETE FROM folders WHERE id=?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(n > 0)
    }

    pub fn clear_folder_files(&self, folder_id: i64) -> Result<(), String> {
        self.lock()
            .execute("DELETE FROM files WHERE folder_id=?1", params![folder_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_file(
        &self,
        folder_id: i64,
        path: &str,
        filename: &str,
        extension: &str,
        size: i64,
        modified: i64,
        content: &str,
        category: &str,
        is_image: bool,
        sha256: &str,
    ) -> Result<i64, String> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO files(folder_id,path,filename,extension,size,modified,indexed_at,content,category,is_image,sha256)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
             ON CONFLICT(path) DO UPDATE SET
               folder_id=excluded.folder_id, filename=excluded.filename, extension=excluded.extension,
               size=excluded.size, modified=excluded.modified, indexed_at=excluded.indexed_at,
               content=excluded.content, category=excluded.category, is_image=excluded.is_image, sha256=excluded.sha256",
            params![
                folder_id, path, filename, extension, size, modified, now_iso(), content, category,
                if is_image { 1 } else { 0 }, sha256
            ],
        )
        .map_err(|e| e.to_string())?;
        conn.query_row("SELECT id FROM files WHERE path=?1", params![path], |r| r.get(0))
            .map_err(|e| e.to_string())
    }

    pub fn delete_file_record(&self, id: i64) -> Result<bool, String> {
        let n = self
            .lock()
            .execute("DELETE FROM files WHERE id=?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(n > 0)
    }

    pub fn file_by_id(&self, id: i64) -> Result<Option<FileRecord>, String> {
        self.lock()
            .query_row(
                "SELECT id,folder_id,path,filename,extension,size,modified,indexed_at,category,is_image
                 FROM files WHERE id=?1",
                params![id],
                map_file_no_snippet,
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn folder_roots(&self) -> Result<Vec<String>, String> {
        let conn = self.lock();
        let mut stmt = conn.prepare("SELECT path FROM folders").map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn search_files(
        &self,
        user_id: i64,
        query: &str,
        category: &str,
        sort: &str,
        limit: i64,
    ) -> Result<Vec<FileRecord>, String> {
        let q = query.trim();
        if !q.is_empty() {
            let _ = self.record_search(user_id, q);
        }
        let limit = limit.clamp(1, 200);
        let category = if category.is_empty() { "ALL" } else { category };
        let conn = self.lock();
        let order = match sort {
            "date_asc" => "f.modified ASC",
            "size_desc" => "f.size DESC",
            "size_asc" => "f.size ASC",
            "name_asc" => "f.filename COLLATE NOCASE ASC",
            "relevance" if !q.is_empty() => "rank ASC, f.modified DESC",
            _ => "f.modified DESC",
        };
        if q.is_empty() {
            let sql = format!(
                "SELECT f.id,f.folder_id,f.path,f.filename,f.extension,f.size,f.modified,f.indexed_at,
                        f.category,f.is_image,COALESCE(substr(f.content,1,220),'')
                 FROM files f
                 WHERE (?1='ALL' OR f.category=?1)
                 ORDER BY {order} LIMIT ?2"
            );
            let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![category, limit], map_file_with_snippet)
                .map_err(|e| e.to_string())?;
            return rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string());
        }
        let terms: Vec<String> = q
            .split_whitespace()
            .take(8)
            .map(|t| format!("\"{}\"*", t.replace('"', "\"\"")))
            .collect();
        let fts_query = if terms.is_empty() {
            String::new()
        } else {
            terms.join(" AND ")
        };
        let sql = format!(
            "SELECT f.id,f.folder_id,f.path,f.filename,f.extension,f.size,f.modified,f.indexed_at,
                    f.category,f.is_image,
                    snippet(files_fts, 1, '', '', '…', 18),
                    bm25(files_fts) AS rank
             FROM files_fts JOIN files f ON f.id=files_fts.rowid
             WHERE files_fts MATCH ?1 AND (?2='ALL' OR f.category=?2)
             ORDER BY {order} LIMIT ?3"
        );
        let attempt = (|| -> Result<Vec<FileRecord>, String> {
            let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![fts_query, category, limit], map_file_with_snippet)
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
        })();
        if let Ok(rows) = attempt {
            if !rows.is_empty() {
                return Ok(rows);
            }
        }
        let like = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        let fallback_order = if sort == "relevance" { "f.modified DESC" } else { order };
        let sql = format!(
            "SELECT f.id,f.folder_id,f.path,f.filename,f.extension,f.size,f.modified,f.indexed_at,
                    f.category,f.is_image,COALESCE(substr(f.content,1,220),'')
             FROM files f
             WHERE (f.filename LIKE ?1 ESCAPE '\\' OR f.content LIKE ?1 ESCAPE '\\' OR f.path LIKE ?1 ESCAPE '\\')
               AND (?2='ALL' OR f.category=?2)
             ORDER BY {fallback_order} LIMIT ?3"
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![like, category, limit], map_file_with_snippet)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    fn record_search(&self, user_id: i64, query: &str) -> Result<(), String> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO search_history(user_id,query,created_at) VALUES(?1,?2,?3)",
            params![user_id, query, now_iso()],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM search_history WHERE user_id=?1 AND id NOT IN
             (SELECT id FROM search_history WHERE user_id=?1 ORDER BY id DESC LIMIT 50)",
            params![user_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn search_history(&self, user_id: i64) -> Result<Vec<SearchHistoryItem>, String> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare("SELECT id,query,created_at FROM search_history WHERE user_id=?1 ORDER BY id DESC LIMIT 20")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![user_id], |r| {
                Ok(SearchHistoryItem {
                    id: r.get(0)?,
                    query: r.get(1)?,
                    created_at: r.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn clear_search_history(&self, user_id: i64) -> Result<(), String> {
        self.lock()
            .execute("DELETE FROM search_history WHERE user_id=?1", params![user_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn add_saved_search(&self, user_id: i64, name: &str, query: &str) -> Result<SavedSearch, String> {
        let conn = self.lock();
        let created_at = now_iso();
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM saved_searches WHERE user_id=?1",
                params![user_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if count >= 50 {
            return Err("Saved search limit reached (50)".to_string());
        }
        conn.execute(
            "INSERT INTO saved_searches(user_id,name,query,created_at) VALUES(?1,?2,?3,?4)",
            params![user_id, name, query, created_at],
        )
        .map_err(|e| e.to_string())?;
        Ok(SavedSearch {
            id: conn.last_insert_rowid(),
            name: name.to_string(),
            query: query.to_string(),
            created_at,
        })
    }

    pub fn list_saved_searches(&self, user_id: i64) -> Result<Vec<SavedSearch>, String> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare("SELECT id,name,query,created_at FROM saved_searches WHERE user_id=?1 ORDER BY id DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![user_id], |r| {
                Ok(SavedSearch {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    query: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn delete_saved_search(&self, user_id: i64, id: i64) -> Result<bool, String> {
        let n = self
            .lock()
            .execute(
                "DELETE FROM saved_searches WHERE id=?1 AND user_id=?2",
                params![id, user_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(n > 0)
    }

    pub fn storage_stats(&self) -> Result<StorageStats, String> {
        let conn = self.lock();
        let (total_files, total_size): (i64, i64) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(size),0) FROM files",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        let folders: i64 = conn
            .query_row("SELECT COUNT(*) FROM folders", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT category,COUNT(*),COALESCE(SUM(size),0) FROM files
                 GROUP BY category ORDER BY SUM(size) DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(CategoryStat {
                    category: r.get(0)?,
                    count: r.get(1)?,
                    total_size: r.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let categories = rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        Ok(StorageStats {
            total_files,
            total_size,
            categories,
            folders,
        })
    }

    pub fn vault_insert(
        &self,
        uid: &str,
        user_id: i64,
        filename: &str,
        mime: &str,
        size: i64,
        blob: &[u8],
        share_html: &str,
    ) -> Result<(), String> {
        self.lock()
            .execute(
                "INSERT INTO vault_items(vault_uid,user_id,filename,mime,size,blob,share_html,created_at)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![uid, user_id, filename, mime, size, blob, share_html, now_iso()],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn vault_list(&self, user_id: i64) -> Result<Vec<VaultItem>, String> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT id,vault_uid,filename,mime,size,created_at,share_html IS NOT NULL
                 FROM vault_items WHERE user_id=?1 ORDER BY id DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![user_id], |r| {
                Ok(VaultItem {
                    id: r.get(0)?,
                    vault_uid: r.get(1)?,
                    filename: r.get(2)?,
                    mime: r.get(3)?,
                    size: r.get(4)?,
                    created_at: r.get(5)?,
                    has_share: r.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn vault_get(&self, user_id: i64, uid: &str) -> Result<Option<(String, String, Vec<u8>, Option<String>)>, String> {
        self.lock()
            .query_row(
                "SELECT filename,mime,blob,share_html FROM vault_items WHERE vault_uid=?1 AND user_id=?2",
                params![uid, user_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn audit_list(&self, user_id: Option<i64>, limit: i64) -> Result<Vec<AuditEntry>, String> {
        let conn = self.lock();
        let limit = limit.clamp(1, 500);
        let mut out = Vec::new();
        if let Some(uid) = user_id {
            let mut stmt = conn
                .prepare("SELECT a.id,a.user_id,COALESCE(u.username,'system'),a.action,a.target,a.detail,a.created_at FROM audit_log a LEFT JOIN users u ON u.id=a.user_id WHERE a.user_id=?1 ORDER BY a.id DESC LIMIT ?2")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![uid, limit], map_audit)
                .map_err(|e| e.to_string())?;
            for row in rows {
                out.push(row.map_err(|e| e.to_string())?);
            }
        } else {
            let mut stmt = conn
                .prepare("SELECT a.id,a.user_id,COALESCE(u.username,'system'),a.action,a.target,a.detail,a.created_at FROM audit_log a LEFT JOIN users u ON u.id=a.user_id ORDER BY a.id DESC LIMIT ?1")
                .map_err(|e| e.to_string())?;
            let rows = stmt.query_map(params![limit], map_audit).map_err(|e| e.to_string())?;
            for row in rows {
                out.push(row.map_err(|e| e.to_string())?);
            }
        }
        Ok(out)
    }

    pub fn maintenance(&self) -> Result<(), String> {
        let conn = self.lock();
        conn.execute_batch("PRAGMA optimize; ANALYZE; VACUUM;")
            .map_err(|e| format!("Database maintenance failed: {e}"))
    }

    pub fn vault_delete(&self, user_id: i64, uid: &str) -> Result<bool, String> {
        let n = self
            .lock()
            .execute(
                "DELETE FROM vault_items WHERE vault_uid=?1 AND user_id=?2",
                params![uid, user_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(n > 0)
    }
}

fn map_audit(r: &rusqlite::Row<'_>) -> rusqlite::Result<AuditEntry> {
    Ok(AuditEntry {
        id: r.get(0)?,
        user_id: r.get(1)?,
        username: r.get(2)?,
        action: r.get(3)?,
        target: r.get(4)?,
        detail: r.get(5)?,
        created_at: r.get(6)?,
    })
}

fn map_file_no_snippet(r: &rusqlite::Row<'_>) -> rusqlite::Result<FileRecord> {
    Ok(FileRecord {
        id: r.get(0)?,
        folder_id: r.get(1)?,
        path: r.get(2)?,
        filename: r.get(3)?,
        extension: r.get(4)?,
        size: r.get(5)?,
        modified: r.get(6)?,
        indexed_at: r.get(7)?,
        category: r.get(8)?,
        is_image: r.get::<_, i64>(9)? != 0,
        snippet: String::new(),
    })
}

fn map_file_with_snippet(r: &rusqlite::Row<'_>) -> rusqlite::Result<FileRecord> {
    let mut rec = map_file_no_snippet(r)?;
    rec.snippet = r.get::<_, Option<String>>(10)?.unwrap_or_default();
    Ok(rec)
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS users(
  id INTEGER PRIMARY KEY,
  username TEXT NOT NULL UNIQUE COLLATE NOCASE,
  display_name TEXT NOT NULL,
  password_hash TEXT NOT NULL,
  role TEXT NOT NULL DEFAULT 'user',
  failed_attempts INTEGER NOT NULL DEFAULT 0,
  locked_until TEXT,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS sessions(
  id INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  token_hash TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL,
  expires_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS privacy_acceptances(
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  policy_version TEXT NOT NULL,
  accepted_at TEXT NOT NULL,
  PRIMARY KEY(user_id, policy_version)
);
CREATE TABLE IF NOT EXISTS audit_log(
  id INTEGER PRIMARY KEY,
  user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
  action TEXT NOT NULL,
  target TEXT NOT NULL DEFAULT '',
  detail TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS folders(
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  added_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS files(
  id INTEGER PRIMARY KEY,
  folder_id INTEGER NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
  path TEXT NOT NULL UNIQUE,
  filename TEXT NOT NULL,
  extension TEXT NOT NULL DEFAULT '',
  size INTEGER NOT NULL DEFAULT 0,
  modified INTEGER NOT NULL DEFAULT 0,
  indexed_at TEXT NOT NULL,
  content TEXT NOT NULL DEFAULT '',
  category TEXT NOT NULL DEFAULT 'OTHER',
  is_image INTEGER NOT NULL DEFAULT 0,
  sha256 TEXT NOT NULL DEFAULT '',
  locked INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_files_folder ON files(folder_id);
CREATE INDEX IF NOT EXISTS idx_files_category ON files(category);
CREATE INDEX IF NOT EXISTS idx_files_modified ON files(modified DESC);
CREATE INDEX IF NOT EXISTS idx_files_size ON files(size DESC);
CREATE INDEX IF NOT EXISTS idx_files_extension ON files(extension);
CREATE INDEX IF NOT EXISTS idx_files_sha256 ON files(sha256);
CREATE INDEX IF NOT EXISTS idx_sessions_user ON sessions(user_id);
CREATE INDEX IF NOT EXISTS idx_sessions_expires ON sessions(expires_at);
CREATE INDEX IF NOT EXISTS idx_audit_created ON audit_log(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_user ON audit_log(user_id);
CREATE TABLE IF NOT EXISTS vault_items(
  id INTEGER PRIMARY KEY,
  vault_uid TEXT NOT NULL UNIQUE,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  filename TEXT NOT NULL,
  mime TEXT NOT NULL,
  size INTEGER NOT NULL,
  blob BLOB NOT NULL,
  share_html TEXT,
  created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_vault_user ON vault_items(user_id);
CREATE TABLE IF NOT EXISTS search_history(
  id INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  query TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_search_history_user ON search_history(user_id);
CREATE TABLE IF NOT EXISTS saved_searches(
  id INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  query TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_saved_searches_user ON saved_searches(user_id);
CREATE VIRTUAL TABLE IF NOT EXISTS files_fts USING fts5(
  filename, content, path, content='files', content_rowid='id', tokenize='unicode61'
);
CREATE TRIGGER IF NOT EXISTS files_ai AFTER INSERT ON files BEGIN
  INSERT INTO files_fts(rowid,filename,content,path) VALUES(new.id,new.filename,COALESCE(new.content,''),new.path);
END;
CREATE TRIGGER IF NOT EXISTS files_ad AFTER DELETE ON files BEGIN
  INSERT INTO files_fts(files_fts,rowid,filename,content,path) VALUES('delete',old.id,old.filename,COALESCE(old.content,''),old.path);
END;
CREATE TRIGGER IF NOT EXISTS files_au AFTER UPDATE ON files BEGIN
  INSERT INTO files_fts(files_fts,rowid,filename,content,path) VALUES('delete',old.id,old.filename,COALESCE(old.content,''),old.path);
  INSERT INTO files_fts(rowid,filename,content,path) VALUES(new.id,new.filename,COALESCE(new.content,''),new.path);
END;
"#;
