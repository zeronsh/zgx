//! Posting: a C function to run on the app's UI thread, from any thread
//! (`zgx_post`). One queue, in the order posts are made, through three
//! phases: before the app runs, posts wait in it (a peer's thread may hear
//! before the window is up); while it runs, the first post into an empty
//! queue wakes the loop, which takes the whole queue at its next turn;
//! once it has ended, what waited is freed unrun, and a post only frees.
//! Nothing runs, wakes or polls while nothing is posted.
use crate::{Callback, compose::FreeFn};
use std::{
    collections::VecDeque,
    ffi::c_void,
    sync::{Mutex, MutexGuard, PoisonError},
};

/// A post: its function, its words, and what frees them, called once as it
/// drops, run or not.
pub(crate) struct Posted {
    f: Option<Callback>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
}
// SAFETY: the caller's: `zgx_post` hands the words to whatever thread runs
// or frees them.
unsafe impl Send for Posted {}
impl Posted {
    fn run(self) {
        if let Some(f) = self.f {
            // SAFETY: the caller's.
            unsafe { f(self.data, self.user) };
        }
    }
}
impl Drop for Posted {
    fn drop(&mut self) {
        if let Some(free) = self.free {
            // SAFETY: the caller's: its words, freed once.
            unsafe { free(self.data, self.user) }
        }
    }
}

enum Phase {
    /// No app has run yet: posts wait.
    Before,
    /// An app runs: this wakes its loop.
    Running(Box<dyn Fn() + Send>),
    /// It has ended: a post only frees. (A page's app never ends.)
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Ended,
}
pub(crate) struct Posts(Mutex<(Phase, VecDeque<Posted>)>);
/// The process's: one app runs at a time.
pub(crate) static POSTS: Posts = Posts::new();

impl Posts {
    pub(crate) const fn new() -> Self {
        Posts(Mutex::new((Phase::Before, VecDeque::new())))
    }
    fn lock(&self) -> MutexGuard<'_, (Phase, VecDeque<Posted>)> {
        // What runs or frees runs outside the lock: nothing panics in it.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Queues `posted`, waking the loop if it is the first waiting; frees
    /// it (outside the lock: a free may post) once the app has ended.
    pub(crate) fn post(&self, posted: Posted) {
        let mut posts = self.lock();
        let (phase, waiting) = &mut *posts;
        match phase {
            Phase::Ended => {
                drop(posts);
                drop(posted);
            }
            Phase::Before => waiting.push_back(posted),
            Phase::Running(wake) => {
                // Woken already for those waiting.
                let first = waiting.is_empty();
                waiting.push_back(posted);
                if first {
                    wake();
                }
            }
        }
    }
    /// The app runs, woken by `wake`: what was posted before runs at its
    /// first turn.
    pub(crate) fn start(&self, wake: Box<dyn Fn() + Send>) {
        let mut posts = self.lock();
        if !posts.1.is_empty() {
            wake();
        }
        posts.0 = Phase::Running(wake);
    }
    /// Runs what waits, in order (on the UI thread, at the loop's turn);
    /// what those post waits for the next.
    pub(crate) fn deliver(&self) {
        let batch = std::mem::take(&mut self.lock().1);
        for posted in batch {
            posted.run();
        }
    }
    /// The app has ended: what waits is freed unrun, and a post from now on
    /// only frees.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn end(&self) {
        let mut posts = self.lock();
        posts.0 = Phase::Ended;
        let left = std::mem::take(&mut posts.1);
        drop(posts);
        drop(left);
    }
}

/// Runs `f(data, user)` on the app's UI thread at its next turn, waking it;
/// posts run in the order they were made, those made before the app runs
/// at its first turn. `free(data, user)`, if given, is called exactly
/// once: after `f`, or in its place once the app has ended, or as it ends
/// (then on the UI thread; on this one, for a post after it ended). Safe
/// from any thread; nothing runs or wakes while nothing is posted.
///
/// # Safety
/// `f` and `free` may be called with `data` and `user` on the UI thread
/// (`free` on this one, once the app has ended).
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_post(
    f: Option<Callback>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
) {
    POSTS.post(Posted {
        f,
        data,
        user,
        free,
    });
}

/// Runs `f(data, user)` off the app's UI thread, then `free(data, user)`
/// if given: on a thread of its own on the desktop; in a page, which has
/// one thread, at its next turn (a task the browser runs after what it
/// has queued: `f` mustn't wait there). What it makes goes to the
/// interface by `zgx_post`. False if it couldn't start: `free` is then
/// called here, `f` never.
///
/// # Safety
/// `f` and `free` may be called with `data` and `user` on another thread.
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_background(
    f: Option<Callback>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
) -> bool {
    background(Posted {
        f,
        data,
        user,
        free,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn background(job: Posted) -> bool {
    // A thread not made drops its closure, and so frees the job.
    std::thread::Builder::new()
        .name("zgx-background".into())
        .spawn(move || job.run())
        .is_ok()
}

#[cfg(target_arch = "wasm32")]
fn background(job: Posted) -> bool {
    use wasm_bindgen::{JsCast, closure::Closure};
    let job = std::rc::Rc::new(std::cell::Cell::new(Some(job)));
    let held = job.clone();
    let run = Closure::once_into_js(move || {
        if let Some(job) = held.take() {
            job.run();
        }
    });
    let set = web_sys::window().map(|w| w.set_timeout_with_callback(run.unchecked_ref()));
    if !matches!(set, Some(Ok(_))) {
        drop(job.take());
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc, Condvar,
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
    };

    /// What the posts of a test did: each post's runs and frees, the order
    /// runs came in, and whether any ran after the app ended.
    #[derive(Default)]
    struct Seen {
        runs: Vec<AtomicU32>,
        frees: Vec<AtomicU32>,
        order: Mutex<Vec<usize>>,
        ended: AtomicBool,
        after_end: AtomicU32,
        freed_before_run: AtomicU32,
    }
    impl Seen {
        fn new(n: usize) -> Arc<Self> {
            Arc::new(Seen {
                runs: (0..n).map(|_| AtomicU32::new(0)).collect(),
                frees: (0..n).map(|_| AtomicU32::new(0)).collect(),
                ..Seen::default()
            })
        }
    }
    unsafe extern "C" fn ran(data: *mut c_void, user: *mut c_void) {
        // SAFETY: the test's: a live `Seen`, and a post's number.
        let (seen, id) = (unsafe { &*(data as *const Seen) }, user as usize);
        if seen.ended.load(Ordering::SeqCst) {
            seen.after_end.fetch_add(1, Ordering::SeqCst);
        }
        if seen.frees[id].load(Ordering::SeqCst) > 0 {
            seen.freed_before_run.fetch_add(1, Ordering::SeqCst);
        }
        seen.runs[id].fetch_add(1, Ordering::SeqCst);
        seen.order.lock().unwrap().push(id);
    }
    unsafe extern "C" fn freed(data: *mut c_void, user: *mut c_void) {
        // SAFETY: as `ran`'s.
        let seen = unsafe { &*(data as *const Seen) };
        seen.frees[user as usize].fetch_add(1, Ordering::SeqCst);
    }
    fn posted(seen: &Arc<Seen>, id: usize) -> Posted {
        Posted {
            f: Some(ran),
            data: Arc::as_ptr(seen) as *mut c_void,
            user: id as *mut c_void,
            free: Some(freed),
        }
    }

    /// Posts made before the app runs wait, and run at its first turn, in
    /// order, each freed after it runs; a post after it ends only frees.
    #[test]
    fn posts_before_the_app_wait_for_it_and_after_it_only_free() {
        let posts = Posts::new();
        let seen = Seen::new(11);
        for id in 0..10 {
            posts.post(posted(&seen, id));
        }
        assert_eq!(
            seen.order.lock().unwrap().len(),
            0,
            "nothing runs before the app"
        );
        assert!(seen.frees.iter().all(|f| f.load(Ordering::SeqCst) == 0));
        let wakes = Arc::new(AtomicUsize::new(0));
        let w = wakes.clone();
        posts.start(Box::new(move || {
            w.fetch_add(1, Ordering::SeqCst);
        }));
        assert_eq!(
            wakes.load(Ordering::SeqCst),
            1,
            "woken once for what waited"
        );
        posts.deliver();
        assert_eq!(*seen.order.lock().unwrap(), (0..10).collect::<Vec<_>>());
        assert_eq!(seen.freed_before_run.load(Ordering::SeqCst), 0);
        posts.end();
        seen.ended.store(true, Ordering::SeqCst);
        posts.post(posted(&seen, 10));
        assert_eq!(
            seen.runs[10].load(Ordering::SeqCst),
            0,
            "not run after the end"
        );
        for (id, free) in seen.frees.iter().enumerate() {
            assert_eq!(free.load(Ordering::SeqCst), 1, "post {id} freed once");
        }
        posts.deliver();
        assert_eq!(seen.after_end.load(Ordering::SeqCst), 0);
    }

    /// The loop is woken once for the posts waiting together, and never
    /// while nothing is posted.
    #[test]
    fn the_loop_wakes_once_for_what_waits_and_never_for_nothing() {
        let posts = Posts::new();
        let wakes = Arc::new(AtomicUsize::new(0));
        let w = wakes.clone();
        posts.start(Box::new(move || {
            w.fetch_add(1, Ordering::SeqCst);
        }));
        assert_eq!(wakes.load(Ordering::SeqCst), 0, "nothing posted: no wake");
        posts.deliver();
        let seen = Seen::new(200);
        for id in 0..100 {
            posts.post(posted(&seen, id));
        }
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        posts.deliver();
        for id in 100..200 {
            posts.post(posted(&seen, id));
        }
        assert_eq!(wakes.load(Ordering::SeqCst), 2);
        posts.deliver();
        assert_eq!(seen.order.lock().unwrap().len(), 200);
        posts.end();
    }

    /// Four threads post a thousand each while a UI thread runs them as
    /// woken, and the app ends while they still post: each thread's posts
    /// run in its order, none after the end, each freed exactly once (after
    /// it ran, or in its place), whether it waited before the app, ran, was
    /// waiting as it ended, or came after.
    #[test]
    fn four_threads_posts_run_in_order_and_free_once_racing_the_end() {
        const THREADS: usize = 4;
        const EACH: usize = 1000;
        let posts = Arc::new(Posts::new());
        let seen = Seen::new(THREADS * EACH);
        // The loop's wakes: a flag and a condition, as winit's proxy is.
        let woken = Arc::new((Mutex::new(false), Condvar::new()));
        let go = Arc::new(std::sync::Barrier::new(THREADS + 1));
        let posters: Vec<_> = (0..THREADS)
            .map(|t| {
                let (posts, seen, go) = (posts.clone(), seen.clone(), go.clone());
                std::thread::spawn(move || {
                    for i in 0..EACH {
                        // Some before the app runs.
                        if i == 50 {
                            go.wait();
                        }
                        posts.post(posted(&seen, t * EACH + i));
                        // Paced, so the end comes while they still post.
                        std::thread::sleep(std::time::Duration::from_micros(20));
                    }
                })
            })
            .collect();
        go.wait();
        let w = woken.clone();
        posts.start(Box::new(move || {
            *w.0.lock().unwrap() = true;
            w.1.notify_one();
        }));
        // The UI thread: runs what waits as woken, and ends the app once
        // about half have run, the posters still going.
        let ran_before_end = {
            let (posts, seen, woken) = (posts.clone(), seen.clone(), woken.clone());
            std::thread::spawn(move || {
                loop {
                    let mut flag = woken.0.lock().unwrap();
                    while !*flag {
                        flag = woken.1.wait(flag).unwrap();
                    }
                    *flag = false;
                    drop(flag);
                    posts.deliver();
                    let ran = seen.order.lock().unwrap().len();
                    if ran >= THREADS * EACH / 2 {
                        posts.end();
                        seen.ended.store(true, Ordering::SeqCst);
                        return ran;
                    }
                }
            })
            .join()
            .unwrap()
        };
        for poster in posters {
            poster.join().unwrap();
        }
        posts.deliver();
        let order = seen.order.lock().unwrap().clone();
        assert_eq!(order.len(), ran_before_end, "none ran after the end");
        assert_eq!(seen.after_end.load(Ordering::SeqCst), 0);
        assert!(
            ran_before_end < THREADS * EACH,
            "the end raced posts still coming"
        );
        for t in 0..THREADS {
            let mine: Vec<usize> = order.iter().copied().filter(|id| id / EACH == t).collect();
            assert!(
                mine.windows(2).all(|w| w[0] < w[1]),
                "thread {t}'s posts in order"
            );
            // What ran of a thread's is its first posts: none skipped.
            assert!(mine.iter().enumerate().all(|(i, id)| id % EACH == i));
        }
        for (id, free) in seen.frees.iter().enumerate() {
            assert_eq!(
                free.load(Ordering::SeqCst),
                1,
                "post {id} freed exactly once"
            );
            assert!(seen.runs[id].load(Ordering::SeqCst) <= 1);
        }
        assert_eq!(seen.freed_before_run.load(Ordering::SeqCst), 0);
    }

    /// What `zgx_background` did with its job: the thread `f` ran on, and
    /// the one `free` was called on, after it.
    struct Job {
        ran_on: Mutex<Option<std::thread::ThreadId>>,
        freed: std::sync::mpsc::Sender<(Option<std::thread::ThreadId>, std::thread::ThreadId)>,
    }
    unsafe extern "C" fn job_ran(data: *mut c_void, _: *mut c_void) {
        // SAFETY: the test's `Job`, live until it's freed.
        let job = unsafe { &*(data as *const Job) };
        *job.ran_on.lock().unwrap() = Some(std::thread::current().id());
    }
    unsafe extern "C" fn job_freed(data: *mut c_void, _: *mut c_void) {
        // SAFETY: the test's `Job`, given up here.
        let job = unsafe { Box::from_raw(data as *mut Job) };
        let ran_on = *job.ran_on.lock().unwrap();
        let _ = job.freed.send((ran_on, std::thread::current().id()));
    }

    #[test]
    fn background_work_runs_on_a_thread_of_its_own_then_frees() {
        let (freed, told) = std::sync::mpsc::channel();
        let job = Box::into_raw(Box::new(Job {
            ran_on: Mutex::new(None),
            freed,
        }));
        // SAFETY: `job` is the callbacks', freed by `job_freed`.
        let started = unsafe {
            zgx_background(
                Some(job_ran),
                job.cast(),
                std::ptr::null_mut(),
                Some(job_freed),
            )
        };
        assert!(started);
        let (ran_on, freed_on) = told
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("freed");
        assert_eq!(ran_on, Some(freed_on), "ran, then freed, on one thread");
        assert_ne!(freed_on, std::thread::current().id(), "not this one");
    }
}
