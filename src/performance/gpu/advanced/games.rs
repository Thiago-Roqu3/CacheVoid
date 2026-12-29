//! Offline checks only. Neither driver version nor model proves that a game received shaders.
use super::{Memory, egui, gib, tr};

fn geforce([major, _, branch, patch]: [u16; 4]) -> Option<u32> {
    // Windows x.y.16.2147 corresponds to NVIDIA 621.47.
    (major >= 20 && (10..20).contains(&branch) && patch < 10000)
        .then(|| u32::from(branch % 10) * 10000 + u32::from(patch))
}

#[derive(Debug, PartialEq)]
enum Check {
    Meets,
    UpdateWindows,
    UpdateDriver,
    Verify,
}
fn shaders(build: Option<u32>, vendor: u32, name: &str, driver: Option<[u16; 4]>) -> Check {
    match build {
        Some(n) if n < 26100 => return Check::UpdateWindows,
        None => return Check::Verify,
        _ => {}
    }
    let Some(version) = driver else {
        return Check::Verify;
    };
    let label = name.to_ascii_uppercase();
    let passes = match vendor {
        0x10de if label.contains("RTX") => geforce(version).map(|v| v >= 62101),
        0x8086
            if label.contains("ARC")
                && label
                    .split_whitespace()
                    .any(|w| matches!(w, "B570" | "B580")) =>
        {
            Some(version >= [32, 0, 101, 9150])
        }
        // Adrenalin marketing versions cannot be inferred from the Windows KMD.
        _ => None,
    };
    match passes {
        Some(true) => Check::Meets,
        Some(false) => Check::UpdateDriver,
        None => Check::Verify,
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    gpu: &Memory,
    build: Option<u32>,
    driver: Option<[u16; 4]>,
    disk: u64,
    ac: u64,
) {
    let name = gpu.label();
    let nv = driver.filter(|_| gpu.vendor == 0x10de).and_then(geforce);
    let version = match (driver, nv) {
        (_, Some(n)) => format!("{}.{:02}", n / 100, n % 100),
        (Some([a, b, c, d]), None) => format!("{a}.{b}.{c}.{d}"),
        _ => "—".into(),
    };
    ui.weak(format!(
        "Windows {}    ·    Driver {version}",
        build.map_or_else(|| "—".into(), |b| b.to_string())
    ));
    if !matches!(gpu.vendor, 0x10de | 0x1002 | 0x8086) {
        return;
    }
    let status = match shaders(build, gpu.vendor, &name, driver) {
        Check::Meets => tr!(
            "Pré-requisitos detectados",
            "Prerequisites detected",
            "Requisitos detectados"
        ),
        Check::UpdateWindows => tr!(
            "Requer Windows 11 24H2 ou posterior",
            "Requires Windows 11 24H2 or later",
            "Requiere Windows 11 24H2 o posterior"
        ),
        Check::UpdateDriver => tr!(
            "Driver abaixo do mínimo",
            "Driver below minimum",
            "Controlador inferior al mínimo"
        ),
        Check::Verify => tr!(
            "Conferir modelo e driver",
            "Check model and driver",
            "Revisar modelo y controlador"
        ),
    };
    ui.label(format!("Advanced Shader Delivery   ·   {status}"));
    if disk != u64::MAX && gib(disk) < 10. {
        ui.weak(tr!("Pouco espaço no volume do perfil. Evite cache ilimitado e libere espaço antes de recompilar shaders.","Low free space on the profile drive. Avoid unlimited cache and free space before rebuilding shaders.","Poco espacio en el disco del perfil. Evita la caché ilimitada y libera espacio antes de recompilar."));
    }
    if ac == 0 && gpu.architecture != 1 {
        ui.weak(tr!(
            "Na bateria. Compare na tomada antes de escolher a GPU dedicada.",
            "On battery. Compare on AC before selecting the discrete GPU.",
            "Con batería. Compara conectado a la corriente antes de elegir la GPU dedicada."
        ));
    }
    ui.collapsing(tr!("Ajustes no jogo e no driver","Game and driver settings","Ajustes en el juego y el controlador"),|ui|{
        ui.weak(tr!("Guia manual. Confirme o suporte do jogo e da loja à entrega de shaders. Não há confirmação de download.","Manual guide. Check shader delivery support in the game and store. Download is unconfirmed.","Guía manual. Comprueba la entrega de sombreadores en el juego y la tienda. No se confirma la descarga."));
        let tips=match gpu.vendor {
            0x10de=>{
                ui.label("Advanced Shader Delivery   ·   RTX  /  621.01+");
                if nv.is_some_and(|n|n>=59597) {
                    ui.weak(tr!("DX12 • Após atualizar o driver, confira Auto Shader Compilation no NVIDIA App. A primeira execução ainda pode compilar shaders.","DX12 • After a driver update, check Auto Shader Compilation in the NVIDIA App. The first run may still compile shaders.","DX12 • Tras actualizar el controlador, consulta Auto Shader Compilation en NVIDIA App. El primer inicio aún puede compilar sombreadores."));
                }
                [
                    tr!("Priorize Reflex no jogo. Sem Reflex, teste Baixa latência Ultra por jogo, se disponível.","Prefer in-game Reflex. Without Reflex, test Ultra Low Latency per title if available.","Prioriza Reflex. Sin Reflex, prueba latencia ultrabaja por juego si está disponible."),
                    tr!("Em RTX, compare nativo e DLSS Qualidade. Teste Smooth Motion só em placas e títulos compatíveis sem outro gerador ativo.","On RTX, compare native with DLSS Quality. Test Smooth Motion only on supported cards and titles with other generators off.","En RTX, compara nativo con DLSS Calidad. Prueba Smooth Motion solo en tarjetas y juegos compatibles sin otro generador activo."),
                    tr!("No painel NVIDIA, teste 30 FPS em segundo plano por jogo. Mantenha o limite em primeiro plano separado.","In NVIDIA Control Panel, try a per-game 30 FPS background cap. Keep the foreground cap separate.","En el panel NVIDIA, prueba 30 FPS en segundo plano por juego. Separa el límite de primer plano.")
                ]
            },
            0x1002=>{
                ui.label("Advanced Shader Delivery   ·   RDNA 1–4  /  Adrenalin 26.6.1+");
                [
                    tr!("Priorize Anti-Lag 2 no jogo. Evite combinar Chill com Anti-Lag clássico ou Boost.","Prefer in-game Anti-Lag 2. Avoid combining Chill with classic Anti-Lag or Boost.","Prioriza Anti-Lag 2 en el juego. Evita combinar Chill con Anti-Lag clásico o Boost."),
                    tr!("Compare FSR Qualidade com nativo, sem RSR. Teste AFMF só sem outra geração de quadros ativa.","Compare FSR Quality with native, without RSR. Test AFMF only when other frame generation is off.","Compara FSR Calidad con nativo sin RSR. Prueba AFMF sin otro generador activo."),
                    tr!("Em integradas, comece com UMA automática. No Boost, confira a nitidez ao mover a câmera.","For integrated GPUs, start with automatic UMA. With Boost, check sharpness during camera motion.","En integradas, comienza con UMA automática. Con Boost, revisa la nitidez al mover la cámara.")
                ]
            },
            _=>{
                ui.label("Advanced Shader Delivery   ·   Arc B570 / B580, Core Ultra 2 / 3  ·  32.0.101.9150+");
                [
                    tr!("Em DX12, use XeLL quando disponível. Em DX9 e DX11, teste baixa latência no driver.","In DX12, use XeLL if available. For DX9 and DX11, test driver low latency.","En DX12, usa XeLL si está disponible. En DX9 y DX11, prueba baja latencia del controlador."),
                    tr!("Compare XeSS Qualidade com nativo antes de testar geração de quadros.","Compare XeSS Quality with native before testing frame generation.","Compara XeSS Calidad con nativo antes de probar la generación de fotogramas."),
                    tr!("Em Arc de desktop, consulte Resizable BAR no painel Intel 3D. Na bateria, confira Endurance Gaming.","On desktop Arc, check Resizable BAR in the Intel 3D panel. On battery, check Endurance Gaming.","En Arc de escritorio, consulta Resizable BAR en Intel 3D. Con batería, comprueba Endurance Gaming.")
                ]
            }
        };
        for tip in tips {ui.label(tip);}
    });
}

#[test]
fn version_and_model_are_checked_per_vendor() {
    let nv = |b, d| shaders(b, 0x10de, "NVIDIA GeForce RTX 4060", Some([32, 0, 16, d]));
    assert_eq!(geforce([32, 0, 16, 2147]), Some(62147));
    assert_eq!(geforce([32, 0, 16, 12345]), None);
    assert_eq!(nv(Some(26100), 2101), Check::Meets);
    assert_eq!(nv(Some(26100), 2100), Check::UpdateDriver);
    assert_eq!(nv(Some(22631), 2147), Check::UpdateWindows);
    assert_eq!(nv(None, 2147), Check::Verify);
    for (vendor, name, target) in [
        (0x8086, "Intel(R) Arc(TM) B580", Check::Meets),
        (0x8086, "Intel Arc A770", Check::Verify),
        (0x1002, "AMD Radeon RX 7600", Check::Verify),
        (0x10de, "GeForce GTX 1060", Check::Verify),
    ] {
        assert_eq!(
            shaders(Some(26200), vendor, name, Some([32, 0, 101, 9150])),
            target
        );
        assert_eq!(shaders(Some(26200), vendor, name, None), Check::Verify);
    }
}
