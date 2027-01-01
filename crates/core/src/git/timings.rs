//! How long the reads of a big repository take, on one of your own: ignored, as it says numbers and judges nothing.
//!
//! `ARTOO_TIME_REPO=<folder> cargo test --release -p artoo-core --lib git::timings -- --ignored --nocapture`

use super::*;
use std::time::Instant;

/// The middle one of five.
fn time<T>(what: &str, f: impl Fn() -> T) {
    let mut took: Vec<_> = (0..5)
        .map(|_| {
            let from = Instant::now();
            std::hint::black_box(f());
            from.elapsed()
        })
        .collect();
    took.sort();
    println!("{:>9.1} ms  {what}", took[2].as_secs_f64() * 1000.);
}

#[test]
#[ignore]
fn timings() {
    let root = std::env::var("ARTOO_TIME_REPO").expect("ARTOO_TIME_REPO names the repository");
    let root = Path::new(&root);
    let repo = Repo::open(root).unwrap();
    println!("{} files in Code's tree", repo.working_files(200_000).len());
    time("open", || Repo::open(root));
    time("working_summary: each poll", || repo.working_summary());
    time("working_files: Code's tree", || repo.working_files(200_000));
    time("all_files: search everywhere", || repo.all_files(200_000));
    time("working_tree: the changes' diff", || {
        repo.working_tree(DiffSettings::default(), false)
    });
    time("working_groups: the changes' page", || {
        repo.working_groups(DiffSettings::default())
    });
    // The same look by itself, which says how busy the computer is.
    time("  one status", || repo.working_look());
    let settings = DiffSettings::default();
    let disk = || {
        repo.inner
            .diff_index_to_workdir(None, Some(&mut working_options(settings)))
            .unwrap()
    };
    time("  the index against the disk", || disk().deltas().len());
    let head = repo.inner.head().unwrap().peel_to_tree().unwrap();
    time("  HEAD against the index", || {
        repo.inner
            .diff_tree_to_index(Some(&head), None, Some(&mut diff::options(settings)))
            .unwrap()
            .deltas()
            .len()
    });
    println!("{} changes", repo.working_look().unwrap().count);
}

/// A repository of your own, as changed as it is: the one look gives what libgit2's own two do.
#[test]
#[ignore]
fn one_look_gives_what_two_do() {
    let root = std::env::var("ARTOO_TIME_REPO").expect("ARTOO_TIME_REPO names the repository");
    let repo = Repo::open(Path::new(&root)).unwrap();
    super::tests::same_as_libgit2(&repo);
}
