use loom::{sync::Arc, thread};

use crate::*;

/// DivBufShared::len races with DivBufMut::extend
#[test]
fn len_extend_race() {
    loom::model(|| {
        let dbs = Arc::new(DivBufShared::from(vec![0, 1]));
        let mut dbm = dbs.try_mut().unwrap();
        let writer = thread::spawn(move || {
            dbm.extend([2, 3].iter());
        });
        let len = dbs.len();
        writer.join().unwrap();
        assert!(len == 2 || len == 4);
    });
}

/// A reader and writer thread race.  The reader must see the entire buffer
/// either as it was before the writer modified it, or after.
#[test]
fn reader_vs_writer() {
    loom::model(|| {
        let dbs = Arc::new(DivBufShared::from(vec![0; 2]));
        let dbsr = dbs.clone();
        let dbsw = dbs.clone();
        let reader = thread::spawn(move || loop {
            if let Ok(db) = dbsr.try_const() {
                for i in 0..db.len() {
                    assert_eq!(db[0], db[i]);
                }
                break;
            } else {
                loom::thread::yield_now();
            }
        });
        let writer = thread::spawn(move || loop {
            if let Ok(mut db) = dbsw.try_mut() {
                for i in 0..db.len() {
                    db[i] = 42;
                }
                break;
            } else {
                loom::thread::yield_now();
            }
        });
        reader.join().unwrap();
        writer.join().unwrap();
    })
}

/// A writer-writer thread race.  When both threads have finished, the
/// divbufshared must either contain all values written by the first thread, or
/// all written by the second.
#[test]
fn writer_vs_writer() {
    loom::model(|| {
        let dbs = Arc::new(DivBufShared::from(vec![0; 2]));
        let dbs1 = dbs.clone();
        let dbs2 = dbs.clone();
        let w0 = thread::spawn(move || loop {
            if let Ok(mut db) = dbs1.try_mut() {
                for i in 0..db.len() {
                    db[i] = 42;
                    loom::thread::yield_now();
                }
                break;
            } else {
                loom::thread::yield_now();
            }
        });
        let w1 = thread::spawn(move || loop {
            if let Ok(mut db) = dbs2.try_mut() {
                for i in (0..db.len()).rev() {
                    db[i] = 43;
                    loom::thread::yield_now();
                }
                break;
            } else {
                loom::thread::yield_now();
            }
        });
        w0.join().unwrap();
        w1.join().unwrap();
        let db = dbs.try_const().unwrap();
        for i in 0..db.len() {
            assert_eq!(db[0], db[i]);
        }
    })
}

/// Upgrade a `DivBufInaccessible` while a writer is (or was) live.  The reader
/// must see the entire buffer either as it was before the writer modified it,
/// or after.
#[test]
fn inaccessible_vs_writer() {
    loom::model(|| {
        let dbs = Arc::new(DivBufShared::from(vec![0; 2]));
        let mut dbm = dbs.try_mut().unwrap();
        let dbi = dbm.clone_inaccessible();
        let writer = thread::spawn(move || {
            for i in 0..dbm.len() {
                dbm[i] = 42;
                loom::thread::yield_now();
            }
        });
        let reader = thread::spawn(move || loop {
            if let Ok(db) = dbi.try_const() {
                for i in 0..db.len() {
                    assert_eq!(db[0], db[i]);
                    loom::thread::yield_now();
                }
                break;
            } else {
                loom::thread::yield_now();
            }
        });
        writer.join().unwrap();
        reader.join().unwrap();
    })
}

/// Drop a `DivBuf` and its `DivBufShared` on different threads.  The inner
/// buffer must be freed exactly once.
#[test]
fn drop_divbuf_vs_divbufshared() {
    loom::model(|| {
        let dbs = DivBufShared::from(vec![0, 1]);
        let db = dbs.try_const().unwrap();
        let t_db = thread::spawn(move || drop(db));
        let t_dbs = thread::spawn(move || drop(dbs));
        t_db.join().unwrap();
        t_dbs.join().unwrap();
    })
}

/// A unique `DivBuf::try_mut` races `DivBufShared::try_const`.  They must not
/// both succeed.
#[test]
fn divbuf_try_mut_vs_try_const() {
    loom::model(|| {
        let dbs = Arc::new(DivBufShared::from(vec![0; 2]));
        let db = dbs.try_const().unwrap();
        let dbs_c = dbs.clone();
        let t_mut = thread::spawn(move || db.try_mut());
        let t_const = thread::spawn(move || dbs_c.try_const());
        let mut_res = t_mut.join().unwrap();
        let const_res = t_const.join().unwrap();
        // Hold both results so a successful `try_mut` cannot drop before
        // `try_const` runs; they must not both be live.
        assert!(mut_res.is_err() || const_res.is_err());
        if let Ok(mut dbm) = mut_res {
            for i in 0..dbm.len() {
                dbm[i] = 42;
            }
        }
        if let Ok(db) = const_res {
            for i in 0..db.len() {
                assert_eq!(db[i], 0);
            }
        }
    })
}
