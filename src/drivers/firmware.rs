use super::*;
pub(super) const ASUS: &str = "https://www.asus.com/supportonly/prime%20b550m-a/helpdesk_bios/";
pub(super) fn supported(info: &Info) -> bool {
    info.vendor
        .trim()
        .eq_ignore_ascii_case("ASUSTeK COMPUTER INC.")
        && info.board.trim().eq_ignore_ascii_case("PRIME B550M-A")
}
pub(super) fn site(info: &Info) -> Option<&'static str> {
    if supported(info) {
        return Some(ASUS);
    }
    let brand = format!("{} {}", info.system, info.vendor).to_lowercase();
    [
        ("lenovo", "https://pcsupport.lenovo.com/"),
        ("dell", "https://www.dell.com/support/home/"),
        ("hewlett", "https://support.hp.com/drivers"),
        ("hp ", "https://support.hp.com/drivers"),
        ("acer", "https://www.acer.com/support"),
        ("asustek", "https://www.asus.com/support/download-center/"),
        ("gigabyte", "https://www.gigabyte.com/Support"),
        ("micro-star", "https://www.msi.com/support"),
        ("asrock", "https://www.asrock.com/support/"),
    ]
    .into_iter()
    .find(|(brand_id, _)| brand.contains(brand_id))
    .map(|(_, url)| url)
}
#[derive(Clone)]
pub(super) struct Release {
    pub version: u32,
    pub digest: String,
    pub description: String,
}
impl Release {
    fn parse(html: &str) -> Option<Self> {
        // Only a stable release with a matching model, file and digest on the OEM page.
        html.split("<div>Version ")
            .skip(1)
            .filter_map(|section| {
                let raw = section.split_once("</div>")?.0;
                if raw.len() != 4 || !raw.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let version = raw.parse().ok()?;
                let (header, tail) = section.split_once("SHA-256")?;
                if header.len() > 1024 || header.to_ascii_lowercase().contains("beta") {
                    return None;
                }
                let digest = tail.split_once('：')?.1.trim_start().get(..64)?;
                if !digest.bytes().all(|b| b.is_ascii_hexdigit())
                    || !html.contains(&format!(
                        "/pub/ASUS/mb/BIOS/PRIME-B550M-A-ASUS-{version}.zip"
                    ))
                {
                    return None;
                }
                let description = tail
                    .split_once("downloadDateDesc\">")
                    .map(|(_, s)| {
                        s.split('<')
                            .next()
                            .unwrap_or("")
                            .chars()
                            .take(300)
                            .collect()
                    })
                    .unwrap_or_default();
                Some(Self {
                    version,
                    digest: digest.to_ascii_lowercase(),
                    description,
                })
            })
            .max_by_key(|r| r.version)
    }
    pub(super) fn latest() -> io::Result<Self> {
        let bytes = crate::updates::get(
            "www.asus.com",
            "/supportonly/prime%20b550m-a/helpdesk_bios/",
            3 * 1024 * 1024,
        )?;
        Self::parse(&String::from_utf8_lossy(&bytes))
            .ok_or_else(|| io::Error::other("ASUS · formato indisponível"))
    }
    pub(super) fn save(&self) -> io::Result<String> {
        use std::io::Write;
        let name = format!("PRIME-B550M-A-ASUS-{}.zip", self.version);
        let bytes = crate::updates::get(
            "dlcdnets.asus.com",
            &format!("/pub/ASUS/mb/BIOS/{name}"),
            64 * 1024 * 1024,
        )?;
        if !bytes.starts_with(b"PK\x03\x04") || crate::sha256_hex(&bytes) != self.digest {
            return Err(io::Error::other("ASUS SHA-256"));
        }
        let dest = library::data(&name)?;
        let mut file = std::fs::File::create_new(&dest)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        Ok(dest.display().to_string())
    }
}
#[test]
fn exact_board_and_stable_only() {
    let mut hw = Info {
        vendor: "ASUSTeK COMPUTER INC.".into(),
        board: "PRIME B550M-A WIFI".into(),
        ..Default::default()
    };
    assert!(!supported(&hw));
    hw.board = "PRIME B550M-A".into();
    assert!(supported(&hw));
    let page = format!(
        "<div>Version 3645</div>SHA-256 ：{} /pub/ASUS/mb/BIOS/PRIME-B550M-A-ASUS-3645.zip",
        "b".repeat(64)
    );
    assert_eq!(Release::parse(&page).unwrap().version, 3645);
    for bad in [
        page.replace("SHA-256", "Beta SHA-256"),
        page.replace("ASUS-3645", "ASUS-3644"),
        page.replace('b', "x"),
    ] {
        assert!(Release::parse(&bad).is_none());
    }
}
#[test]
#[ignore = "Read ASUS catalog and verify archive in memory only"]
fn official_digest() {
    let release = Release::latest().unwrap();
    let data = crate::updates::get(
        "dlcdnets.asus.com",
        &format!(
            "/pub/ASUS/mb/BIOS/PRIME-B550M-A-ASUS-{}.zip",
            release.version
        ),
        64 * 1024 * 1024,
    )
    .unwrap();
    assert_eq!(crate::sha256_hex(&data), release.digest);
}
