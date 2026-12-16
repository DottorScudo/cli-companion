use super::*;
use std::time::Duration;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
const SESSION: &str = "tab-1";

/// Radice degli allegati di prova, vuota.
fn temp_root(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cc-attachments-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Mette nello staging e allega alla sessione `session` un file di prova.
fn store(root: &Path, session: &str, id: &str, name: &str, bytes: &[u8]) {
    stage_bytes(root, id, name, bytes).unwrap();
    Claimed::take(root, session, &ids(&[id])).unwrap();
}

#[test]
fn bytes_are_staged_with_a_clean_name_and_a_detected_type() {
    let root = temp_root("bytes");
    let staged_png = stage_bytes(&root, "att-1-1", "..\\..\\incollata.png", PNG).unwrap();
    assert_eq!(staged_png.name, "incollata.png");
    assert_eq!((staged_png.mime.as_str(), staged_png.size), ("image/png", PNG.len() as u64));
    assert!(root.join("staging").join("att-1-1").join("incollata.png").is_file());
    assert_eq!(staged(&root, "att-1-1").unwrap(), staged_png);

    let text = stage_bytes(&root, "att-1-2", "CON.txt", b"ciao").unwrap();
    assert_eq!((text.name.as_str(), text.mime.as_str()), ("_CON.txt", "text/plain"));
    // Nessun file fuori dallo staging, qualunque sia il nome.
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn staging_rejects_bad_ids_names_and_oversized_files() {
    let root = temp_root("reject");
    assert!(stage_bytes(&root, "../x", "a.txt", b"x").is_err());
    assert!(stage_bytes(&root, "att-1-1", " . ", b"x").is_err());
    let big = vec![0u8; ATTACHMENT_SIZE_MAX as usize + 1];
    assert!(stage_bytes(&root, "att-1-2", "big.bin", &big).unwrap_err().contains("10 MB"));
    // Anche un lettore che va oltre il limite durante la copia.
    assert!(stage(&root, "att-1-3", "grows.bin", &big[..]).unwrap_err().contains("10 MB"));
    assert!(!root.join("staging").join("att-1-3").exists());
    assert!(staged(&root, "att-1-2").is_err() && staged(&root, "att-9-9").is_err());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn files_are_staged_from_their_path() {
    let root = temp_root("file");
    let source_dir = temp_root("file-source");
    fs::create_dir_all(&source_dir).unwrap();
    let source = source_dir.join("rapporto.pdf");
    fs::write(&source, b"%PDF-1.7 ...").unwrap();
    let staged_pdf = stage_file(&root, "att-1-1", &source).unwrap();
    assert_eq!((staged_pdf.name.as_str(), staged_pdf.mime.as_str()), ("rapporto.pdf", "application/pdf"));
    assert!(source.is_file(), "la sorgente resta");

    assert!(stage_file(&root, "att-1-2", &source_dir).unwrap_err().contains("non è un file"));
    assert!(stage_file(&root, "att-1-3", &source_dir.join("manca.txt")).is_err());
    let big = source_dir.join("big.bin");
    fs::write(&big, vec![0u8; ATTACHMENT_SIZE_MAX as usize + 1]).unwrap();
    assert!(stage_file(&root, "att-1-4", &big).unwrap_err().contains("10 MB"));
    assert!(!root.join("staging").join("att-1-4").exists());
    let _ = fs::remove_dir_all(source_dir);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn claiming_moves_staged_files_into_the_session_and_release_brings_them_back() {
    let root = temp_root("claim");
    stage_bytes(&root, "att-1-1", "a.txt", b"a").unwrap();
    stage_bytes(&root, "att-1-2", "b.png", PNG).unwrap();
    let claimed = Claimed::take(&root, SESSION, &ids(&["att-1-1", "att-1-2"])).unwrap();
    assert_eq!(claimed.attachments().iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["a.txt", "b.png"]);
    let stored = layout::stored_file(&root, SESSION, &claimed.attachments()[1]).unwrap();
    assert_eq!(read(&stored).unwrap(), PNG);
    assert!(staged(&root, "att-1-1").is_err());

    claimed.release();
    assert!(staged(&root, "att-1-1").is_ok() && staged(&root, "att-1-2").is_ok());
    assert!(!stored.exists());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_missing_attachment_releases_the_ones_already_claimed() {
    let root = temp_root("claim-missing");
    stage_bytes(&root, "att-1-1", "a.txt", b"a").unwrap();
    let err = Claimed::take(&root, SESSION, &ids(&["att-1-1", "att-1-9"])).unwrap_err();
    assert_eq!(err, NOT_STAGED);
    assert!(staged(&root, "att-1-1").is_ok());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_staged_attachment_can_be_claimed_only_once() {
    let root = temp_root("claim-once");
    stage_bytes(&root, "att-1-1", "a.txt", b"a").unwrap();
    let first = Claimed::take(&root, SESSION, &ids(&["att-1-1"])).unwrap();
    assert!(Claimed::take(&root, "tab-2", &ids(&["att-1-1"])).is_err());
    assert_eq!(first.attachments().len(), 1);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn claiming_nothing_touches_no_folder() {
    let root = temp_root("claim-none");
    assert!(Claimed::take(&root, SESSION, &[]).unwrap().attachments().is_empty());
    assert!(!root.exists());
    assert!(Claimed::take(&root, "../x", &ids(&["att-1-1"])).is_err());
}

#[test]
fn a_session_lists_its_attachments_and_finds_their_files() {
    let root = temp_root("list");
    assert!(list(&root, SESSION).unwrap().is_empty(), "sessione senza allegati");
    store(&root, SESSION, "att-1-2", "b.png", PNG);
    store(&root, SESSION, "att-1-1", "a.txt", b"a");
    store(&root, "tab-2", "att-1-3", "c.txt", b"c");
    // Una cartella che non e' un allegato si salta.
    fs::create_dir_all(layout::session_dir(&root, SESSION).unwrap().join("vuota")).unwrap();

    let listed = list(&root, SESSION).unwrap();
    assert_eq!(listed.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["att-1-1", "att-1-2"]);
    assert_eq!((listed[1].name.as_str(), listed[1].mime.as_str()), ("b.png", "image/png"));

    let path = stored_path(&root, SESSION, "att-1-2").unwrap();
    assert_eq!(read(&path).unwrap(), PNG);
    assert_eq!(stored_path(&root, SESSION, "att-1-3").unwrap_err(), NOT_FOUND, "di un'altra sessione");
    assert_eq!(stored_path(&root, SESSION, "vuota").unwrap_err(), NOT_FOUND);
    assert!(stored_path(&root, SESSION, "../att-1-3").is_err());
    assert!(list(&root, "../tab-2").is_err());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn discard_and_forget_clean_up_a_session() {
    let root = temp_root("discard");
    for id in ["att-1-1", "att-1-2"] {
        store(&root, SESSION, id, "f.txt", b"x");
    }
    store(&root, "tab-2", "att-1-3", "f.txt", b"x");
    discard(&root, SESSION, &ids(&["att-1-1", "att-9-9", "../x"]));
    let listed = |s: &str| list(&root, s).unwrap().into_iter().map(|a| a.id).collect::<Vec<_>>();
    assert_eq!(listed(SESSION), ["att-1-2"]);

    forget_session(&root, SESSION);
    assert!(!layout::session_dir(&root, SESSION).unwrap().exists());
    assert_eq!(listed("tab-2"), ["att-1-3"], "le altre sessioni restano");
    forget_session(&root, SESSION);
    forget_session(&root, "../x");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn stale_entries_are_the_ones_modified_before_the_cutoff() {
    let cutoff = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
    let entries = vec![
        (PathBuf::from("old"), cutoff - Duration::from_secs(1)),
        (PathBuf::from("exact"), cutoff),
        (PathBuf::from("new"), cutoff + Duration::from_secs(1)),
    ];
    assert_eq!(stale(entries, cutoff), vec![PathBuf::from("old")]);
}

#[test]
fn purging_the_staging_removes_only_stale_uploads() {
    let root = temp_root("purge");
    purge_staging(&root, SystemTime::now());
    assert!(!root.exists(), "senza staging non crea nulla");
    stage_bytes(&root, "att-1-1", "a.txt", b"a").unwrap();
    purge_staging(&root, SystemTime::now() - Duration::from_secs(3600));
    assert!(staged(&root, "att-1-1").is_ok());
    purge_staging(&root, SystemTime::now() + Duration::from_secs(1));
    assert!(staged(&root, "att-1-1").is_err());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn reading_a_missing_attachment_is_a_clear_error() {
    let root = temp_root("read");
    assert_eq!(read(&root.join("nope")).unwrap_err(), NOT_FOUND);
}

#[test]
fn unused_staged_attachments_are_discarded_and_missing_ones_ignored() {
    let root = temp_root("discard-staged");
    stage_bytes(&root, "att-1-1", "a.txt", b"a").unwrap();
    stage_bytes(&root, "att-1-2", "b.txt", b"b").unwrap();
    discard_staged(&root, &ids(&["att-1-1", "att-9-9", "../x"]));
    assert!(staged(&root, "att-1-1").is_err());
    assert!(staged(&root, "att-1-2").is_ok());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn staging_an_id_already_in_use_keeps_the_existing_attachment() {
    let root = temp_root("reuse");
    let first = stage_bytes(&root, "att-1-1", "a.txt", b"a").unwrap();
    let err = stage_bytes(&root, "att-1-1", "a.txt", b"altro").unwrap_err();
    assert!(err.contains("gia' presente"), "{err}");
    assert!(stage_bytes(&root, "att-1-1", "b.txt", b"b").is_err(), "anche con un altro nome");
    assert_eq!(staged(&root, "att-1-1").unwrap(), first, "l'allegato valido resta");
    fs::remove_dir_all(&root).unwrap();
}

/// Creare un link simbolico su Windows richiede privilegi: il test gira su Unix.
#[cfg(unix)]
#[test]
fn symlinks_are_never_followed() {
    use std::os::unix::fs::symlink;
    let root = temp_root("symlink");
    let outside = temp_root("symlink-outside");
    fs::create_dir_all(&outside).unwrap();
    let secret = outside.join("segreto.txt");
    fs::write(&secret, b"segreto").unwrap();

    // Un allegato della sessione il cui unico file e' un link a un file esterno.
    store(&root, SESSION, "att-1-1", "a.txt", b"a");
    let dir = layout::stored_dir(&root, SESSION, "att-1-1").unwrap();
    fs::remove_file(dir.join("a.txt")).unwrap();
    symlink(&secret, dir.join("a.txt")).unwrap();
    assert_eq!(stored_path(&root, SESSION, "att-1-1").unwrap_err(), NOT_FOUND);
    assert!(list(&root, SESSION).unwrap().is_empty());
    assert_eq!(read(&dir.join("a.txt")).unwrap_err(), NOT_FOUND);

    // Lo stesso nello staging.
    let staged_dir = layout::staged_dir(&root, "att-1-2").unwrap();
    fs::create_dir_all(&staged_dir).unwrap();
    symlink(&secret, staged_dir.join("b.txt")).unwrap();
    assert!(staged(&root, "att-1-2").is_err());
    fs::remove_dir_all(&root).unwrap();
    fs::remove_dir_all(&outside).unwrap();
}
