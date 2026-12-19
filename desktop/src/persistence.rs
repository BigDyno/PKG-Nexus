//! A single FIFO owns the directory pins, OS lock and all blocking work.
//! Under Model's mutex we only copy immutable inputs, assign a generation
//! and try_send. Execution barriers have their own generation-bound receipt.
use super::*;
use crate::recovery::Recovery;
use nexus_engine::queue::persistence::{Attempt, Snapshot};
use pkg_nexus::queue_store::{Evidence, Store};
use std::{collections::BTreeMap, path::Path, sync::mpsc::SyncSender, thread::JoinHandle};

const EDIT_LIMIT: u64 = 2;
// Reserve room for intent, acceptance and terminal writes even during edits.
const CAPACITY: usize = EDIT_LIMIT as usize + 3;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq, Default)]
pub(super) enum Storage {
    Ready,
    Saving,
    Review,
    Uncertain,
    #[default]
    Unavailable,
}

#[derive(Default)]
struct Health {
    committed: AtomicU64,
    failed: AtomicBool,
}

struct Write {
    resolve: Option<bool>,
    generation: u64,
    queue: Queue,
    attempts: BTreeMap<u64, Attempt>,
    reply: Option<oneshot::Sender<u64>>,
}

pub(super) struct Receipt {
    generation: u64,
    reply: oneshot::Receiver<u64>,
}

impl Receipt {
    pub(super) async fn acknowledged(self) -> bool {
        self.reply.await == Ok(self.generation)
    }
}

struct Worker {
    tx: SyncSender<Write>,
    thread: JoinHandle<()>,
    health: Arc<Health>,
}

#[derive(Default)]
pub(super) struct Persistence {
    pub(super) review: Option<Recovery>,
    worker: Option<Worker>,
    initial: Storage,
    generation: u64,
    pub(super) attempts: BTreeMap<u64, Attempt>,
}

impl Persistence {
    pub(super) fn start(dir: &Path) -> (Self, Queue) {
        Self::spawn(dir.to_owned(), |store, snapshot| {
            store.save(snapshot).map_err(|_| ())?;
            Ok(snapshot.generation())
        })
    }

    fn spawn(
        dir: PathBuf,
        mut save: impl FnMut(&mut Store, &Snapshot) -> std::result::Result<u64, ()> + Send + 'static,
    ) -> (Self, Queue) {
        let (tx, rx) = sync_channel::<Write>(CAPACITY);
        let (ready, init) = sync_channel(1);
        let health = Arc::new(Health::default());
        let state = health.clone();
        let thread = std::thread::Builder::new()
            .name("queue-store".into())
            .spawn(move || {
                let Ok(mut store) = Store::application(&dir) else {
                    return;
                };
                let mut originals = store.originals().ok();
                let (mut current, last_id, initial, review) = if let Some(bytes) = &originals {
                    let slots = bytes.review();
                    let (generation, last) = slots.limits();
                    let history = [&slots.primary, &slots.backup].iter().any(
                        |slot| matches!(slot, Evidence::Historical(s) if !s.items().is_empty()),
                    );
                    if !history && !slots.protected() && slots.committed_generation().is_ok() {
                        originals = None;
                        (generation, last, Storage::Ready, None)
                    } else {
                        let review = Recovery::new(slots);
                        if review.can_clear() {
                            // Still on the owning worker, before publishing Ready.
                            // Resolve rechecks both original files and clears backup first.
                            let empty = Queue::empty_after(last);
                            let cleared = generation
                                .checked_add(1)
                                .and_then(|next| Snapshot::capture(&empty, next, |_| None).ok())
                                .filter(|next| store.resolve(bytes, next, false).is_ok());
                            if let Some(next) = cleared {
                                originals = None;
                                (next.generation(), last, Storage::Ready, None)
                            } else {
                                state.failed.store(true, Ordering::Release);
                                (generation, last, Storage::Uncertain, None)
                            }
                        } else {
                            (generation, last, Storage::Review, Some(review))
                        }
                    }
                } else {
                    // A read failure must not relinquish the acquired lock.
                    (0, 0, Storage::Unavailable, None)
                };
                state.committed.store(current, Ordering::Release);
                if ready.send((current, last_id, initial, review)).is_err() {
                    return;
                }
                for job in rx {
                    if state.failed.load(Ordering::Acquire) {
                        // Drop pending replies, retaining the lock until shutdown.
                        continue;
                    }
                    let result = (|| {
                        if current.checked_add(1) != Some(job.generation) {
                            return Err(());
                        }
                        let snapshot = Snapshot::capture(&job.queue, job.generation, |id| {
                            job.attempts.get(&id).cloned()
                        })
                        .map_err(|_| ())?;
                        let ack = match (job.resolve, originals.as_ref()) {
                            (Some(archive), Some(old)) => {
                                store.resolve(old, &snapshot, archive).map_err(|_| ())?;
                                originals = None;
                                snapshot.generation()
                            }
                            (None, None) => save(&mut store, &snapshot)?,
                            _ => return Err(()),
                        };
                        if ack != job.generation {
                            return Err(());
                        }
                        current = ack;
                        state.committed.store(ack, Ordering::Release);
                        if let Some(reply) = job.reply {
                            reply.send(ack).map_err(|_| ())?;
                        }
                        Ok(())
                    })();
                    if result.is_err() {
                        // Even a matching visible generation cannot prove that sync succeeded.
                        state.failed.store(true, Ordering::Release);
                        let _ = store.inspect().and_then(|review| {
                            review
                                .committed_generation()
                                .map_err(|_| std::io::ErrorKind::InvalidData.into())
                        });
                    }
                }
            });
        let Ok(thread) = thread else {
            return Default::default();
        };
        match init.recv() {
            Ok((generation, last_id, initial, review)) => (
                Self {
                    worker: Some(Worker { tx, thread, health }),
                    generation,
                    initial,
                    review,
                    ..Default::default()
                },
                Queue::empty_after(last_id),
            ),
            Err(_) => {
                let _ = thread.join();
                Default::default()
            }
        }
    }

    pub(super) fn status(&self) -> Storage {
        let Some(w) = &self.worker else {
            return self.initial;
        };
        if w.health.failed.load(Ordering::Acquire) || w.thread.is_finished() {
            Storage::Uncertain
        } else if self.initial != Storage::Ready {
            self.initial
        } else if self.generation != w.health.committed.load(Ordering::Acquire) {
            Storage::Saving
        } else {
            Storage::Ready
        }
    }

    pub(super) fn fail(&mut self) {
        if let Some(w) = &self.worker {
            w.health.failed.store(true, Ordering::Release);
        }
    }

    pub(super) fn writable(&self) -> Result<()> {
        if matches!(self.status(), Storage::Ready | Storage::Saving) {
            Ok(())
        } else {
            Err(Fault::QueueStorage)
        }
    }

    pub(super) fn allow_edit(&self) -> Result<()> {
        self.writable()?;
        let w = self.worker.as_ref().ok_or(Fault::QueueStorage)?;
        if self.generation - w.health.committed.load(Ordering::Acquire) >= EDIT_LIMIT {
            return Err(Fault::Busy);
        }
        Ok(())
    }

    fn enqueue(
        &mut self,
        queue: &Queue,
        reply: Option<oneshot::Sender<u64>>,
        resolve: Option<bool>,
        attempts: BTreeMap<u64, Attempt>,
    ) -> Result<u64> {
        if resolve.is_some() {
            if self.status() != Storage::Review {
                return Err(Fault::QueueStorage);
            }
        } else {
            self.writable()?;
        }
        let Some(generation) = self.generation.checked_add(1) else {
            self.fail();
            return Err(Fault::QueueStorage);
        };
        let w = self.worker.as_ref().ok_or(Fault::QueueStorage)?;
        let job = Write {
            generation,
            queue: queue.clone(),
            attempts,
            resolve,
            reply,
        };
        if w.tx.try_send(job).is_err() {
            self.fail();
            return Err(Fault::QueueStorage);
        }
        self.generation = generation;
        Ok(generation)
    }

    pub(super) fn changed(&mut self, queue: &Queue) -> Result<()> {
        self.enqueue(queue, None, None, self.attempts.clone())
            .map(|_| ())
    }

    pub(super) fn barrier(&mut self, queue: &Queue) -> Result<Receipt> {
        let (tx, reply) = oneshot::channel();
        let generation = self.enqueue(queue, Some(tx), None, self.attempts.clone())?;
        Ok(Receipt { generation, reply })
    }

    pub(super) fn recovered(&mut self, attempts: BTreeMap<u64, Attempt>) {
        self.attempts = attempts;
        self.review = None;
        self.initial = Storage::Ready;
    }

    pub(super) fn resolve(
        &mut self,
        queue: &Queue,
        attempts: &BTreeMap<u64, Attempt>,
        archive: bool,
    ) -> Result<Receipt> {
        let (tx, reply) = oneshot::channel();
        let generation = self.enqueue(queue, Some(tx), Some(archive), attempts.clone())?;
        Ok(Receipt { generation, reply })
    }

    /// Called after freezing the model and joining the active session, outside its mutex.
    pub(super) fn shutdown(self) -> bool {
        let Some(w) = self.worker else { return true };
        drop(w.tx);
        w.thread.join().is_ok()
            && !w.health.failed.load(Ordering::Acquire)
            && self.generation == w.health.committed.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests;
