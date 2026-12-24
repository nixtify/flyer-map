//! The storage of an Aktion in its Durable Object: one table of named blocks in the object's SQLite (`ctx.storage.sql`). A write of several
//! blocks is one `ctx.storage.transactionSync`, which undoes everything when its callback throws. The free plan counts every row written,
//! and each block is one row: a beat is one row, or a handful when the state is saved with it (ARCHITEKTUR.md §5a). That holds only for a table
//! `WITHOUT ROWID`: in an ordinary one the text key is an index of its own, and every block counts twice. [`DoJournal::write`] compares what the
//! platform counted with what it was given and says so in the log when they differ; the edge flow fails on that line.
use fm_aktion::{Fault, Journal};
use js_sys::{Array, Function, Reflect, Uint8Array};
use std::cell::Cell;
use wasm_bindgen::{closure::ScopedClosure, JsCast, JsValue};
use worker::State;

pub struct DoJournal {
    sql: JsValue,
    exec: Function,
    storage: JsValue,
    transaction_sync: Function,
}

/// What a query gave, and how many rows the platform counts as written by it.
struct Ran {
    rows: Array,
    written: usize,
}

fn describe(e: &JsValue) -> String {
    e.as_string().or_else(|| Reflect::get(e, &JsValue::from_str("message")).ok().and_then(|m| m.as_string())).unwrap_or_else(|| "a JavaScript error".into())
}

/// A failure of the host. The one that says the day's allowance is used up is told apart: the devices then keep their edits and wait.
fn fault(e: &JsValue) -> Fault {
    let text = describe(e);
    if text.to_ascii_lowercase().contains("exceeded") || text.to_ascii_lowercase().contains("quota") {
        Fault::Quota
    } else {
        Fault::Failed(text)
    }
}

fn get(of: &JsValue, name: &str) -> Result<JsValue, Fault> {
    Reflect::get(of, &JsValue::from_str(name)).map_err(|e| fault(&e))
}

fn function(of: &JsValue, name: &str) -> Result<Function, Fault> {
    get(of, name)?.dyn_into::<Function>().map_err(|_| Fault::Failed(format!("{name} is not a function")))
}

impl DoJournal {
    pub fn new(state: &State) -> Result<DoJournal, Fault> {
        let raw: &JsValue = state.as_raw().as_ref();
        let storage = get(raw, "storage")?;
        let sql = get(&storage, "sql")?;
        let journal = DoJournal { exec: function(&sql, "exec")?, sql, transaction_sync: function(&storage, "transactionSync")?, storage };
        journal.run("CREATE TABLE IF NOT EXISTS block (k TEXT PRIMARY KEY, v BLOB NOT NULL) WITHOUT ROWID", &[])?;
        journal.adopt_first_table()?;
        Ok(journal)
    }

    /// The first builds of version 8 kept the blocks in an ordinary table, `blocks`. An Aktion from then is taken over once, when its object
    /// first wakes. Only into an empty table: if the old build ran again in between (a deployment taken back), what lies here is the older and
    /// longer history, and the other table is left as it is. Can go when no such object is left (before the release of version 8), together with
    /// the alarm in `object.rs`.
    fn adopt_first_table(&self) -> Result<(), Fault> {
        let old_table = "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'blocks' AND NOT EXISTS (SELECT 1 FROM block)";
        if self.run(old_table, &[])?.rows.length() == 0 {
            return Ok(());
        }
        self.all_or_nothing(|this| {
            this.run("INSERT INTO block (k, v) SELECT k, v FROM blocks", &[])?;
            this.run("DROP TABLE blocks", &[])?;
            Ok(())
        })
    }

    /// Run `work` in a transaction: what it wrote is undone when it fails.
    fn all_or_nothing(&self, work: impl Fn(&DoJournal) -> Result<(), Fault>) -> Result<(), Fault> {
        let mut failed: Option<Fault> = None;
        let called = {
            let slot = &mut failed;
            let mut body = || -> Result<JsValue, JsValue> {
                work(self).map(|()| JsValue::UNDEFINED).map_err(|fault| {
                    *slot = Some(fault);
                    // throwing is how the object is told to undo what was written
                    JsValue::from_str("rolled back")
                })
            };
            let callback = ScopedClosure::borrow_mut(&mut body);
            self.transaction_sync.call1(&self.storage, callback.as_ref())
        };
        match (failed, called) {
            (Some(f), _) => Err(f),
            (None, Err(e)) => Err(fault(&e)),
            (None, Ok(_)) => Ok(()),
        }
    }

    fn run(&self, query: &str, params: &[JsValue]) -> Result<Ran, Fault> {
        let args = Array::new();
        args.push(&JsValue::from_str(query));
        for p in params {
            args.push(p);
        }
        let cursor = self.exec.apply(&self.sql, &args).map_err(|e| fault(&e))?;
        let rows = function(&cursor, "raw")?.call0(&cursor).map_err(|e| fault(&e))?;
        let rows = Array::from(&rows);
        // the count is final once the rows have been read
        let written = get(&cursor, "rowsWritten")?.as_f64().unwrap_or_default() as usize;
        Ok(Ran { rows, written })
    }
}

impl Journal for DoJournal {
    fn get(&mut self, key: &str) -> Result<Option<Vec<u8>>, Fault> {
        let rows = self.run("SELECT v FROM block WHERE k = ?", &[JsValue::from_str(key)])?.rows;
        let Some(row) = rows.iter().next() else { return Ok(None) };
        let cell = Array::from(&row).get(0);
        // a blob comes back as an ArrayBuffer
        Ok(Some(Uint8Array::new(&cell).to_vec()))
    }

    fn write(&mut self, puts: Vec<(String, Vec<u8>)>) -> Result<(), Fault> {
        if puts.is_empty() {
            return Ok(());
        }
        let written = Cell::new(0);
        self.all_or_nothing(|this| {
            for (key, value) in &puts {
                let bytes = Uint8Array::from(value.as_slice());
                let ran = this.run(
                    "INSERT INTO block (k, v) VALUES (?, ?) ON CONFLICT (k) DO UPDATE SET v = excluded.v",
                    &[JsValue::from_str(key), bytes.buffer().into()],
                )?;
                written.set(written.get() + ran.written);
            }
            Ok(())
        })?;
        if written.get() > puts.len() {
            worker::console_error!("over budget: {} blocks cost {} rows", puts.len(), written.get());
        }
        Ok(())
    }
}
