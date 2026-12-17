//! I candidati letti con un `FileSystem` (in produzione `std::fs`, workspace Windows):
//! ogni percorso passa da `rel_path` e da `Root::locate`, quindi un link che esce dalla
//! radice o entra in `.git` non si legge.

use super::image::MAX_ICON_BYTES;
use super::search::IconSource;
use crate::files::{rel_path, FileSystem, RawBody, Root};

pub struct FsSource<'a> {
    fs: &'a dyn FileSystem,
    root: Root,
}

impl<'a> FsSource<'a> {
    /// Sorgente sulla radice `root`, che deve esistere: un disco scollegato o una
    /// cartella sparita e' un errore, non "nessuna favicon".
    pub fn open(fs: &'a dyn FileSystem, root: Root) -> Result<Self, String> {
        fs.canonicalize(&root.dir, &root.dir)?;
        Ok(Self { fs, root })
    }
}

impl IconSource for FsSource<'_> {
    fn read(&self, rel: &str) -> Option<Vec<u8>> {
        let segments = rel_path(rel, self.root.kind).ok()?;
        let file = self.root.locate(self.fs, &segments).ok()?;
        match self.fs.read(&file.path, MAX_ICON_BYTES).ok()?.body {
            RawBody::Bytes(bytes) => Some(bytes),
            RawBody::TooLarge => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::favicon::candidates::plan;
    use crate::favicon::image::ImageKind;
    use crate::favicon::search::search;
    use crate::files::{FakeFileSystem, LocalFileSystem, TempDir};
    use crate::platform::TargetKind;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    fn root() -> Root {
        Root { kind: TargetKind::Wsl, dir: "/p".into() }
    }

    #[test]
    fn reads_a_file_inside_the_root() {
        let fs = FakeFileSystem::default().file("/p/public/favicon.png", PNG);
        let source = FsSource::open(&fs, root()).unwrap();
        assert_eq!(source.read("public/favicon.png").as_deref(), Some(PNG));
        assert_eq!(source.read("missing.png"), None);
    }

    #[test]
    fn a_symlink_leaving_the_root_or_entering_git_is_not_read() {
        let fs = FakeFileSystem::default()
            .link("/p/favicon.png", "/etc/secret.png")
            .file("/etc/secret.png", PNG)
            .link("/p/public", "/p/.git")
            .file("/p/.git/favicon.ico", PNG);
        let source = FsSource::open(&fs, root()).unwrap();
        assert_eq!(source.read("favicon.png"), None);
        assert_eq!(source.read("public/favicon.ico"), None);
        assert_eq!(search(&source, &plan(&[String::new()])), None);
    }

    #[test]
    fn a_file_over_the_cap_is_not_read() {
        let mut big = PNG.to_vec();
        big.resize(usize::try_from(MAX_ICON_BYTES).unwrap() + 1, 0);
        let fs = FakeFileSystem::default().file("/p/favicon.png", &big);
        assert_eq!(FsSource::open(&fs, root()).unwrap().read("favicon.png"), None);
    }

    #[test]
    fn invalid_paths_are_refused_before_touching_the_disk() {
        let fs = FakeFileSystem::default().file("/x.png", PNG);
        let source = FsSource::open(&fs, root()).unwrap();
        for bad in ["../x.png", "/x.png", ".git/x.png", "a\\b.png"] {
            assert_eq!(source.read(bad), None, "{bad}");
        }
        assert_eq!(fs.canonicalized().len(), 1, "solo la verifica della radice");
    }

    #[test]
    fn finds_a_real_favicon_on_disk_and_ignores_one_too_large() {
        let dir = TempDir::new("favicon-local");
        dir.write("index.html", br#"<link rel="icon" href="../outside.png">"#);
        let mut big = PNG.to_vec();
        big.resize(usize::try_from(MAX_ICON_BYTES).unwrap() + 1, 0);
        dir.write("public/favicon.svg", &big);
        dir.write("public/favicon.ico", b"\x00\x00\x01\x00\x01\x00\x10\x10");
        let kind = if cfg!(windows) { TargetKind::Windows } else { TargetKind::Wsl };
        let root = Root { kind, dir: dir.path().to_string_lossy().into_owned() };
        let source = FsSource::open(&LocalFileSystem, root).unwrap();
        let found = search(&source, &plan(&[String::new()])).unwrap();
        assert_eq!((found.source.as_str(), found.kind), ("public/favicon.ico", ImageKind::Ico));
    }

    #[test]
    fn a_missing_root_is_an_error() {
        let fs = FakeFileSystem::default().missing("/p");
        assert!(FsSource::open(&fs, root()).is_err());
    }
}
