//! Salvataggio dall'editor: percorsi, conflitti, fine riga e BOM, file nuovi. I casi
//! logici usano il file system finto (percorsi WSL); quelli sul disco vero una
//! cartella temporanea.

use super::*;
use crate::files::dto::FilesEol;
use crate::files::local::LocalFileSystem;
use crate::files::path::rel_path;
use crate::files::testing::{FakeFileSystem, TempDir};
use crate::files::text::content_hash;

fn root() -> Root {
    Root { kind: TargetKind::Wsl, dir: "/r".into() }
}

/// La radice `/r` con la sottocartella `src`.
fn fake() -> FakeFileSystem {
    FakeFileSystem::default().dir("/r", Vec::new()).dir("/r/src", Vec::new())
}

/// Salvataggio di un file aperto con l'impronta `hash`.
fn save<'a, H: AsRef<str> + ?Sized>(text: &'a str, hash: Option<&'a H>) -> WriteRequest<'a> {
    WriteRequest { text, expected_hash: hash.map(AsRef::as_ref), create: false }
}

/// Creazione di un file nuovo.
fn create(text: &str) -> WriteRequest<'_> {
    WriteRequest { text, expected_hash: None, create: true }
}

fn write(fs: &FakeFileSystem, rel: &str, req: WriteRequest) -> Result<FilesWriteOutcome, String> {
    write_file(fs, &root(), &rel_path(rel, TargetKind::Wsl)?, req)
}

fn saved_file(outcome: FilesWriteOutcome) -> FilesContent {
    match outcome {
        FilesWriteOutcome::Saved { file } => file,
        other => panic!("atteso un salvataggio: {other:?}"),
    }
}

fn conflict(outcome: FilesWriteOutcome) -> Option<FilesContent> {
    match outcome {
        FilesWriteOutcome::Conflict { current } => current,
        other => panic!("atteso un conflitto: {other:?}"),
    }
}

// --- percorsi ---

#[test]
fn traversal_and_absolute_paths_never_reach_the_disk() {
    let fs = fake();
    for bad in ["../x", "src/../../x", "/etc/passwd", "C:\\x", "src\\..\\x", "", ".git/config", "a//b"] {
        assert!(write(&fs, bad, create("x")).is_err(), "{bad}");
    }
    assert!(fs.canonicalized().is_empty(), "rifiutati prima di toccare il disco");
}

#[test]
fn a_link_leaving_the_root_is_refused_for_reading_writing_and_creating() {
    let fs = fake()
        .link("/r/out", "/etc")
        .link("/r/passwd.txt", "/etc/passwd")
        .file("/etc/passwd", b"root")
        .link("/r/git", "/r/.git");
    let hash = content_hash(b"root");
    assert!(write(&fs, "passwd.txt", save("x", Some(&hash))).is_err(), "file dietro un link che esce");
    assert!(write(&fs, "out/passwd", save("x", Some(&hash))).is_err(), "cartella dietro un link che esce");
    assert!(write(&fs, "out/new.txt", create("x")).is_err(), "file nuovo in una cartella che esce");
    assert!(write(&fs, "git/config", create("x")).is_err(), "link verso la cartella di servizio");
    assert_eq!(fs.content("/etc/passwd").unwrap(), b"root");
}

#[test]
fn a_dangling_link_is_not_replaced_by_a_new_file() {
    let fs = fake().link("/r/dangling", "/nowhere/file").missing("/r/dangling");
    assert!(write(&fs, "dangling", create("x")).is_err());
    assert_eq!(fs.content("/r/dangling"), None);
}

#[test]
fn a_link_inside_the_root_saves_its_real_file() {
    let fs = fake().link("/r/alias.rs", "/r/src/main.rs").file("/r/src/main.rs", b"old\n");
    let out = write(&fs, "alias.rs", save("new\n", Some(&content_hash(b"old\n")))).unwrap();
    assert_eq!(saved_file(out).text.as_deref(), Some("new\n"));
    assert_eq!(fs.content("/r/src/main.rs").unwrap(), b"new\n");
}

// --- conflitti ---

#[test]
fn a_file_changed_since_it_was_opened_is_a_conflict_with_its_new_state() {
    let fs = fake().file("/r/a.txt", b"agent wrote this\n");
    let current = conflict(write(&fs, "a.txt", save("mine\n", Some(&content_hash(b"opened\n")))).unwrap());
    let current = current.expect("il file c'e'");
    assert_eq!(current.text.as_deref(), Some("agent wrote this\n"));
    assert_eq!(current.hash, Some(content_hash(b"agent wrote this\n")));
    assert_eq!(fs.content("/r/a.txt").unwrap(), b"agent wrote this\n", "nulla scritto");
}

#[test]
fn a_change_between_the_check_and_the_write_is_still_a_conflict() {
    let opened = content_hash(b"v1\n");
    let fs = fake().file("/r/a.txt", b"v1\n").race("/r/a.txt", Some(b"v2 from agent\n"));
    let current = conflict(write(&fs, "a.txt", save("mine\n", Some(&opened))).unwrap());
    assert_eq!(current.and_then(|c| c.text).as_deref(), Some("v2 from agent\n"));
    assert_eq!(fs.content("/r/a.txt").unwrap(), b"v2 from agent\n");

    let fs = fake().file("/r/a.txt", b"v1\n").race("/r/a.txt", None);
    assert_eq!(conflict(write(&fs, "a.txt", save("mine\n", Some(&opened))).unwrap()), None, "cancellato");
    assert_eq!(fs.content("/r/a.txt"), None, "non si ricrea");
}

#[test]
fn a_file_deleted_since_it_was_opened_is_a_conflict_without_state() {
    let fs = fake().missing("/r/gone.txt");
    let hash = content_hash(b"x");
    let req = WriteRequest { create: true, ..save("x", Some(&hash)) };
    assert_eq!(conflict(write(&fs, "gone.txt", req).unwrap()), None);
    assert_eq!(fs.content("/r/gone.txt"), None);
}

#[test]
fn a_malformed_hash_is_refused() {
    let fs = fake().file("/r/a.txt", b"x");
    for bad in ["", "abc", &"Z".repeat(64)] {
        assert!(write(&fs, "a.txt", save("y", Some(bad))).is_err(), "{bad}");
    }
}

// --- fine riga e BOM ---

#[test]
fn line_endings_and_bom_of_the_original_file_are_kept() {
    let original = b"\xEF\xBB\xBFone\r\ntwo\r\n";
    let fs = fake().file("/r/win.txt", original);
    let file = saved_file(write(&fs, "win.txt", save("one\nTWO\nthree\n", Some(&content_hash(original)))).unwrap());
    let written = fs.content("/r/win.txt").unwrap();
    assert_eq!(written, b"\xEF\xBB\xBFone\r\nTWO\r\nthree\r\n");
    assert_eq!((file.bom, file.eol, file.text.as_deref()), (true, FilesEol::Crlf, Some("one\r\nTWO\r\nthree\r\n")));
    assert_eq!(file.hash, Some(content_hash(&written)), "l'impronta nuova e' quella da rimandare");

    let fs = fake().file("/r/unix.sh", b"#!/bin/sh\necho hi\n");
    let hash = content_hash(b"#!/bin/sh\necho hi\n");
    saved_file(write(&fs, "unix.sh", save("#!/bin/sh\r\necho bye\r\n", Some(&hash))).unwrap());
    assert_eq!(fs.content("/r/unix.sh").unwrap(), b"#!/bin/sh\necho bye\n", "LF resta LF");
}

#[test]
fn a_mixed_file_is_saved_with_its_most_frequent_line_ending() {
    let original = b"a\r\nb\r\nc\n";
    let fs = fake().file("/r/m.txt", original);
    saved_file(write(&fs, "m.txt", save("a\nb\nc\nd\n", Some(&content_hash(original)))).unwrap());
    assert_eq!(fs.content("/r/m.txt").unwrap(), b"a\r\nb\r\nc\r\nd\r\n");
}

#[test]
fn binary_and_non_utf8_files_are_not_saved() {
    let fs = fake().file("/r/bin", b"MZ\x00\x01").file("/r/latin1.txt", b"caf\xe9\n");
    assert!(write(&fs, "bin", save("x", Some(&content_hash(b"MZ\x00\x01")))).unwrap_err().contains("binario"));
    let err = write(&fs, "latin1.txt", save("x", Some(&content_hash(b"caf\xe9\n")))).unwrap_err();
    assert!(err.contains("UTF-8"), "{err}");
    assert_eq!(fs.content("/r/latin1.txt").unwrap(), b"caf\xe9\n");
}

#[test]
fn the_size_cap_is_the_one_of_reading_after_line_endings() {
    let half = usize::try_from(MAX_READ_BYTES / 2).unwrap();
    let fs = fake().file("/r/crlf.txt", b"a\r\n");
    let text = "\n".repeat(half + 1);
    let err = write(&fs, "crlf.txt", save(&text, Some(&content_hash(b"a\r\n")))).unwrap_err();
    assert!(err.contains("limite"), "CRLF raddoppia gli a capo: {err}");
    let huge = "x".repeat(usize::try_from(MAX_READ_BYTES).unwrap() + 1);
    assert!(write(&fs, "new.txt", create(&huge)).is_err());
    assert_eq!(fs.content("/r/crlf.txt").unwrap(), b"a\r\n");
}

// --- file nuovi ---

#[test]
fn a_new_file_is_created_only_when_asked() {
    let fs = fake().missing("/r/src/new.rs");
    let err = write(&fs, "src/new.rs", save::<str>("fn x() {}\n", None)).unwrap_err();
    assert!(err.starts_with("il file non esiste"), "{err}");
    let file = saved_file(write(&fs, "src/new.rs", create("fn x() {}\r\n")).unwrap());
    assert_eq!(fs.content("/r/src/new.rs").unwrap(), b"fn x() {}\n", "nuovo: LF, senza BOM");
    assert_eq!((file.bom, file.eol), (false, FilesEol::Lf));
}

#[test]
fn creating_over_an_existing_file_is_a_conflict() {
    let fs = fake().file("/r/a.txt", b"there");
    let current = conflict(write(&fs, "a.txt", create("mine")).unwrap());
    assert_eq!(current.and_then(|c| c.text).as_deref(), Some("there"));
    let fs = fake().missing("/r/b.txt").race("/r/b.txt", Some(b"agent"));
    let current = conflict(write(&fs, "b.txt", create("mine")).unwrap());
    assert_eq!(current.and_then(|c| c.text).as_deref(), Some("agent"), "creato da altri nel frattempo");
}

#[test]
fn a_new_file_needs_an_existing_folder() {
    let fs = fake().missing("/r/nope").missing("/r/nope/a.txt");
    assert!(write(&fs, "nope/a.txt", create("x")).is_err());
    let fs = fake().file("/r/file", b"x").missing("/r/file/a.txt");
    assert!(write(&fs, "file/a.txt", create("x")).unwrap_err().starts_with("non e' una cartella"));
}

#[test]
fn windows_device_names_and_trailing_dots_are_not_created_on_windows() {
    for name in ["nul", "NUL.txt", "com1.log", "Con ", "a.txt.", "a ", "a?b", "a*b", "a<b", "a|b", "a\"b"] {
        let refused = check_new_name(TargetKind::Windows, name).is_err();
        assert_eq!(refused, cfg!(windows), "{name}");
        assert!(check_new_name(TargetKind::Wsl, name).is_ok(), "{name} in WSL");
    }
    for ok in ["null.txt", "console.log", "com10", "a.b.c", ".env"] {
        assert!(check_new_name(TargetKind::Windows, ok).is_ok(), "{ok}");
    }
}

// --- disco vero ---

fn local_root(dir: &TempDir) -> Root {
    Root { kind: TargetKind::Windows, dir: dir.path().to_string_lossy().into_owned() }
}

fn local_write(dir: &TempDir, rel: &str, req: WriteRequest) -> Result<FilesWriteOutcome, String> {
    write_file(&LocalFileSystem, &local_root(dir), &rel_path(rel, TargetKind::Windows)?, req)
}

#[test]
fn on_disk_the_save_is_atomic_and_keeps_line_endings_and_bom() {
    let dir = TempDir::new("write-disk");
    let original = b"\xEF\xBB\xBFline 1\r\nline 2\r\n";
    dir.write("src/a.txt", original);
    let hash = content_hash(original);
    let file = saved_file(local_write(&dir, "src/a.txt", save("line 1\nline 2\nline 3\n", Some(&hash))).unwrap());
    let written = std::fs::read(dir.path().join("src").join("a.txt")).unwrap();
    assert_eq!(written, b"\xEF\xBB\xBFline 1\r\nline 2\r\nline 3\r\n");
    assert_eq!(file.hash, Some(content_hash(&written)));
    let names: Vec<_> = std::fs::read_dir(dir.path().join("src")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, ["a.txt"], "nessun temporaneo rimasto");

    // L'impronta vecchia non vale piu': un secondo salvataggio con quella e' un conflitto.
    let stale = local_write(&dir, "src/a.txt", save("other\n", Some(&content_hash(original)))).unwrap();
    assert!(conflict(stale).is_some());
    let again = local_write(&dir, "src/a.txt", save("other\n", file.hash.as_deref())).unwrap();
    assert_eq!(saved_file(again).text.as_deref(), Some("other\r\n"));
}

#[test]
fn on_disk_a_new_file_is_created_and_traversal_is_refused() {
    let dir = TempDir::new("write-new");
    dir.write("keep.txt", b"k");
    saved_file(local_write(&dir, "new.md", create("# t\n")).unwrap());
    assert_eq!(std::fs::read(dir.path().join("new.md")).unwrap(), b"# t\n");
    assert!(local_write(&dir, "../escape.txt", create("x")).is_err());
    assert!(!dir.path().parent().unwrap().join("escape.txt").exists());
}

#[cfg(unix)]
#[test]
fn on_disk_a_symlink_leaving_the_root_is_refused() {
    let outside = TempDir::new("write-outside");
    outside.write("secret.txt", b"s");
    let dir = TempDir::new("write-link");
    std::os::unix::fs::symlink(outside.path(), dir.path().join("out")).unwrap();
    std::os::unix::fs::symlink(outside.path().join("secret.txt"), dir.path().join("s.txt")).unwrap();
    std::os::unix::fs::symlink("/nonexistent/x", dir.path().join("dangling")).unwrap();
    assert!(local_write(&dir, "out/secret.txt", save("x", Some(&content_hash(b"s")))).is_err());
    assert!(local_write(&dir, "s.txt", save("x", Some(&content_hash(b"s")))).is_err());
    assert!(local_write(&dir, "out/new.txt", create("x")).is_err());
    assert!(local_write(&dir, "dangling", create("x")).is_err());
    assert_eq!(std::fs::read(outside.path().join("secret.txt")).unwrap(), b"s");
    assert!(!outside.path().join("new.txt").exists());
}
