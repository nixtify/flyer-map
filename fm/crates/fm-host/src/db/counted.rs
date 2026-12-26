//! The database of one request, counting what the request asks of it: for its log line, its `server-timing`, and the tests that bound it.
use super::{Db, DbError, Row, Stmt};
use crate::http::observe::DbStats;
use std::{cell::Cell, future::Future};

pub struct Counted<'a, D> {
    db: &'a D,
    clock: &'a dyn Fn() -> u64,
    stats: Cell<DbStats>,
}

impl<'a, D: Db> Counted<'a, D> {
    pub fn new(db: &'a D, clock: &'a dyn Fn() -> u64) -> Counted<'a, D> {
        Counted { db, clock, stats: Cell::default() }
    }

    pub fn stats(&self) -> DbStats {
        self.stats.get()
    }

    async fn trip<T>(&self, queries: u32, batches: u32, work: impl Future<Output = T>) -> T {
        let started = (self.clock)();
        let answer = work.await;
        let ms = (self.clock)().saturating_sub(started) as f64;
        let s = self.stats.get();
        self.stats.set(DbStats { queries: s.queries + queries, batches: s.batches + batches, ms: s.ms + ms, slowest_ms: s.slowest_ms.max(ms) });
        answer
    }
}

impl<D: Db> Db for Counted<'_, D> {
    async fn all(&self, stmt: &Stmt) -> Result<Vec<Row>, DbError> {
        self.trip(1, 0, self.db.all(stmt)).await
    }

    async fn read<const N: usize>(&self, stmts: [Stmt; N]) -> Result<[Vec<Row>; N], DbError> {
        self.trip(1, 0, self.db.read(stmts)).await
    }

    async fn batch(&self, stmts: &[Stmt]) -> Result<Vec<u64>, DbError> {
        self.trip(0, 1, self.db.batch(stmts)).await
    }
}
