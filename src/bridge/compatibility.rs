//! Verify the native layout independently of presentation resources.
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

const GAME_BUILD: &str = "e04db5c457dd301016e2f22d18bd780b368ae9e3a34653fa363457b42dd17a68";

// These file ranges belong only to GAME_BUILD. The normalized digest still
// covers the PE section table, permissions, relocations and all code and data
// outside the read-only .rsrc section, COFF timestamp and PE checksum.
const LAYOUT: &str = "89335e18bc6b5df72644092b0460aa3d6b5d28e9e200202d90593b11beee8c97";
const SIZE: usize = 22_531_144;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Support {
    Full,
    Limited(sha2::digest::Output<Sha256>),
    Unknown,
}

impl Support {
    pub(super) fn attach(self, row: &mut crate::coach::Row) {
        let hash = match self {
            Self::Unknown => return,
            Self::Full => GAME_BUILD.to_owned(),
            Self::Limited(hash) => format!("{hash:x}"),
        };
        row.insert("game_build_sha256".into(), hash.into());
        if matches!(self, Self::Limited(_)) {
            row.insert("coverage".into(), "layout_only".into());
            row.insert("backup_enabled".into(), false.into());
        }
    }
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn layout(bytes: &mut [u8]) -> String {
    bytes[336..340].fill(0);
    bytes[416..420].fill(0);
    bytes[21_991_936..22_115_840].fill(0);
    digest(bytes)
}

fn inspect(path: &Path, full: &str, compatible: &str) -> io::Result<Support> {
    use io::Read;
    let mut exe = fs::File::open(path)?;
    let meta = exe.metadata()?;
    if !meta.is_file() || meta.len() == 0 {
        return Err(io::Error::other("Expected Ravenswatch.exe"));
    }
    if meta.len() != SIZE as u64 {
        return Ok(Support::Unknown);
    }
    let mut bytes = vec![0; SIZE];
    exe.read_exact(&mut bytes)?;
    if exe.read(&mut [0])? != 0 {
        return Err(io::Error::other("Executable changed during verification"));
    }
    let hash = Sha256::digest(&bytes);
    Ok(if format!("{hash:x}") == full {
        Support::Full
    } else if layout(&mut bytes) == compatible {
        Support::Limited(hash)
    } else {
        Support::Unknown
    })
}

fn check(path: &Path, config: Option<&Path>, full: &str, compatible: &str) -> io::Result<Support> {
    let result = inspect(path, full, compatible);
    let status = match &result {
        Ok(Support::Full) => None,
        Ok(Support::Limited(_)) => Some("layout_only"),
        Ok(Support::Unknown) => Some("unsupported"),
        Err(_) => Some("unreadable"),
    };
    if let Some(dir) = config {
        let marker = dir.join("bridge-compatibility");
        if let Some(reason) = status {
            if let Err(e) = (|| -> crate::Result<()> {
                fs::create_dir_all(dir)?;
                crate::library::atomic(&marker, reason.as_bytes())
            })() {
                eprintln!("Cannot record compatibility status: {e}");
            }
        } else if let Err(e) = fs::remove_file(marker)
            && e.kind() != io::ErrorKind::NotFound
        {
            eprintln!("Cannot clear compatibility status: {e}");
        }
    }
    result.map_err(|e| {
        io::Error::other(format!(
            "Cannot verify Ravenswatch.exe. Check the game folder. {e}"
        ))
    })
}

#[cfg(any(windows, target_os = "linux"))]
pub(crate) fn detect(path: &Path) -> io::Result<Support> {
    let config = if cfg!(test) {
        None
    } else {
        crate::paths::current().ok().map(|p| p.config.as_path())
    };
    check(path, config, GAME_BUILD, LAYOUT)
}

#[cfg(any(windows, target_os = "linux"))]
pub(super) fn require_supported(path: &Path) -> io::Result<Support> {
    match detect(path)? {
        Support::Unknown => Err(io::Error::other(
            "Unverified Ravenswatch layout. Live features paused. History and builds remain available.",
        )),
        support => Ok(support),
    }
}

#[test]
fn game_updates_pause_only_unverified_features_and_recover() {
    let temp = crate::library::tests::Temp::new();
    let dir = &temp.0;
    let exe = dir.join("Ravenswatch.exe");
    let marker = dir.join("bridge-compatibility");
    fs::write(dir.join("bridge.json"), "preserved").unwrap();
    assert!(check(&exe, Some(dir), GAME_BUILD, LAYOUT).is_err());
    assert_eq!(fs::read(&marker).unwrap(), b"unreadable");
    let mut fixture = vec![1; SIZE];
    let full = digest(&fixture);
    let compatible = layout(&mut fixture.clone());
    let probe = || check(&exe, Some(dir), &full, &compatible).unwrap();
    fixture[22_000_000] = 2;
    fs::write(&exe, &fixture).unwrap();
    let limited = probe();
    assert!(matches!(limited, Support::Limited(_)));
    assert_eq!(fs::read(&marker).unwrap(), b"layout_only");
    let mut row = serde_json::json!({"hp":72,"backup_enabled":true,"tile_probe_status":"invalid"})
        .as_object()
        .unwrap()
        .clone();
    limited.attach(&mut row);
    assert_eq!(row["game_build_sha256"], digest(&fixture));
    fixture[336] = 3;
    fs::write(&exe, &fixture).unwrap();
    let another = probe();
    assert!(matches!(another, Support::Limited(_)));
    assert_ne!(another, limited);
    fixture[336] = 1;
    assert_eq!(row["hp"], 72);
    assert_eq!(row["backup_enabled"], false);
    assert!(matches!(
        crate::screens::classify(&row),
        crate::screens::Screen::Blocked
    ));
    for index in [872, 1024, 22_115_840] {
        fixture[index] = 0;
        fs::write(&exe, &fixture).unwrap();
        assert_eq!(probe(), Support::Unknown);
        fixture[index] = 1;
    }
    assert_eq!(fs::read(&marker).unwrap(), b"unsupported");
    fixture[22_000_000] = 1;
    fs::write(&exe, &fixture).unwrap();
    assert_eq!(probe(), Support::Full);
    assert!(!marker.exists());
    assert_eq!(fs::read(dir.join("bridge.json")).unwrap(), b"preserved");
}
