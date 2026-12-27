use super::*;
#[test]
fn simulated_install() {
    let dir = tempfile::tempdir().unwrap();
    let body = INSTALL
        .replace(
            "[Environment]::GetFolderPath('ProgramFiles')",
            "$request.temp",
        )
        .replace("& $tool /export-driver $inf $package", "Export-TestPackage")
        .replace(
            "New-Object -ComObject Microsoft.Update.UpdateColl",
            "New-TestCollection",
        );
    assert!(
        !body.contains("& $tool") && !body.contains("ProgramFiles") && !body.contains("-ComObject")
    );
    let script = format!("{}\n{}", include_str!("fixtures.ps1"), body);
    for case in [
        "success", "missing", "busy", "native", "blocked", "empty", "download", "partial",
    ] {
        let input = serde_json::json!({"case":case,"temp":dir.path()});
        let res = shell::with_input(&script, &input.to_string());
        if case == "success" {
            let result: Installed = serde_json::from_str(&res.unwrap()).unwrap();
            assert_eq!(result.items.len(), 1);
            assert!(result.reboot && result.items[0].ok);
            assert_eq!(result.items[0].old, "1");
            assert_eq!(result.items[0].new, "2");
            assert!(std::path::Path::new(&result.folder).starts_with(dir.path()));
        } else {
            assert!(res.is_err(), "{case}");
        }
    }
}

#[test]
fn simulated_memory_roundtrip() {
    let script = format!(
        r#"
    $script:enabled=$true
    function Get-MMAgent {{ @{{MemoryCompression=$script:enabled}} }}
    function Disable-MMAgent {{param([switch]$MemoryCompression) $script:enabled=$false}}
    function Enable-MMAgent {{param([switch]$MemoryCompression) $script:enabled=$true}}
    function Get-CimInstance {{param($ClassName)
        [pscustomobject]@{{Capacity=16GB;FreePhysicalMemory=5000;TotalVisibleMemorySize=10000}}
    }}
    {}
    "#,
        include_str!("memory.ps1")
    );
    assert_eq!(
        shell::with_input(&script, r#"{"old":true}"#)
            .unwrap()
            .trim(),
        "false"
    );
    assert!(shell::with_input(&script, r#"{"old":false}"#).is_err());
    let inverse = script.replace("\r\n", "\n").replace(
        "$script:enabled=$true\n    function Get",
        "$script:enabled=$false\n    function Get",
    );
    assert_eq!(
        shell::with_input(&inverse, r#"{"old":false}"#)
            .unwrap()
            .trim(),
        "true"
    );
}

#[test]
fn catalog_revalidation() {
    let mock = r#"
        $session=[pscustomobject]@{ClientApplicationID=''}
        $session | Add-Member ScriptMethod CreateUpdateSearcher {
            $s=[pscustomobject]@{Online=$false}
            $s | Add-Member ScriptMethod Search {
                param($criteria)
                $o=@{Title='Fixture';DriverClass='net';DriverHardwareID='PCI\example';EulaAccepted=$true;Identity=@{UpdateID='12345678-1234-1234-1234-123456789abc';RevisionNumber=1}}
                @{ResultCode=2;Updates=@($o)}
            }
            $s
        }
    "#;
    let script = CATALOG.replace(
        "$session = New-Object -ComObject Microsoft.Update.Session",
        mock,
    );
    assert!(!script.contains("-ComObject"));
    let mut offers: Vec<Offer> = serde_json::from_str(&shell::run(&script).unwrap()).unwrap();
    let mut offer = offers.pop().unwrap();
    assert!(offer.valid());
    assert!(shell::with_input(&script, &serde_json::to_string(&offer).unwrap()).is_ok());
    offer.rev += 1;
    assert!(shell::with_input(&script, &serde_json::to_string(&offer).unwrap()).is_err());
}
