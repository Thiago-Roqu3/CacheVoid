//! Public DWORDs from NvApiDriverSettings.h. No undocumented NIP entries.
use crate::localized as tr;
pub(super) const PROFILES: [&str; 6] = [
    "Base Profile",
    "Counter-strike 2",
    "Fortnite",
    "Rocket League",
    "Valorant",
    "Valve Steam WebHelper",
];
pub(super) const COUNT: usize = 16;
pub(super) struct Item {
    pub id: u32,
    pub label: String,
    pub options: &'static [u32],
}
pub(super) const CACHE: u32 = 0x00ac8497;
// PS_SHADERDISKCACHE_MAX_SIZE_DEFAULT, NvApiDriverSettings.h
pub(super) const CACHE_DEFAULT: u32 = 0x4000;
const LOD: u32 = 0x00738e8f;
const FPS: u32 = 0x10835002;
const POWER: u32 = 0x1057eb71;
const QUALITY: u32 = 0x00ce2691;
const SYNC: u32 = 0x00a879cf;
const AA: u32 = 0x10d48a85;
const ANISO: u32 = 0x10d2bb16;
const THREAD: u32 = 0x20c1221e;
pub(super) fn items() -> [Item; COUNT] {
    macro_rules! item {
        ($id:expr,$opts:expr,$a:literal,$b:literal,$c:literal) => {
            Item {
                id: $id,
                options: $opts,
                label: tr!($a, $b, $c),
            }
        };
    }
    [
        item!(
            QUALITY,
            &[20, 10, 0, 0xfffffff6],
            "Filtragem de texturas",
            "Texture filtering",
            "Filtrado de texturas"
        ),
        item!(
            0x0084cd70,
            &[1, 0],
            "Otimização do filtro anisotrópico",
            "Anisotropic filter optimization",
            "Optimización del filtro anisotrópico"
        ),
        item!(
            0x00e73211,
            &[1, 0],
            "Otimização de amostras anisotrópicas",
            "Anisotropic sample optimization",
            "Optimización de muestras anisotrópicas"
        ),
        item!(
            ANISO,
            &[1, 0],
            "Controle do filtro anisotrópico",
            "Anisotropic filtering control",
            "Control del filtro anisotrópico"
        ),
        item!(
            0x0019bb68,
            &[1, 0],
            "Bloquear LOD negativo",
            "Clamp negative LOD bias",
            "Limitar LOD negativo"
        ),
        item!(
            LOD,
            &[0, 3],
            "Ajuste de LOD • valor bruto",
            "LOD bias • raw value",
            "Ajuste de LOD • valor bruto"
        ),
        item!(
            AA,
            &[0, 8],
            "Supersampling de transparência",
            "Transparency supersampling",
            "Supermuestreo de transparencias"
        ),
        item!(
            0x1074c972,
            &[0, 1],
            "Antisserrilhado FXAA",
            "FXAA antialiasing",
            "Antialiasing FXAA"
        ),
        item!(
            0x00198fff,
            &[1, 0],
            "Cache de shaders",
            "Shader cache",
            "Caché de sombreadores"
        ),
        item!(
            CACHE,
            &[CACHE_DEFAULT, u32::MAX],
            "Tamanho do cache de shaders",
            "Shader cache size",
            "Tamaño de la caché de sombreadores"
        ),
        item!(
            POWER,
            &[1, 0, 2],
            "Energia • desempenho máximo pode elevar o consumo",
            "Power • maximum performance may increase consumption",
            "Energía • el máximo rendimiento puede aumentar el consumo"
        ),
        item!(
            THREAD,
            &[1, 2],
            "Otimização por threads • OpenGL",
            "Threaded optimization • OpenGL",
            "Optimización por hilos • OpenGL"
        ),
        item!(
            0x20fdd1f9,
            &[1, 0],
            "Buffer triplo • OpenGL",
            "Triple buffering • OpenGL",
            "Búfer triple • OpenGL"
        ),
        item!(
            SYNC,
            &[0x60925292, 0x08416747, 0x47814940],
            "Sincronização vertical",
            "Vertical sync",
            "Sincronización vertical"
        ),
        item!(
            FPS,
            &[
                0, 30, 40, 45, 48, 60, 72, 75, 90, 117, 120, 141, 144, 162, 165, 180, 237, 240, 360
            ],
            "Limite de quadros",
            "Frame rate limit",
            "Límite de fotogramas"
        ),
        item!(
            0x1035db89,
            &[0],
            "Permitir Ansel no aplicativo",
            "Allow Ansel in application",
            "Permitir Ansel en la aplicación"
        ),
    ]
}
impl Item {
    pub fn applies(&self, index: u8) -> bool {
        // The application permission is meaningful only in a named profile.
        self.id != 0x1035db89 || index != 0
    }
    pub fn supports(&self, n: u32, values: &[u32]) -> bool {
        if !self.options.contains(&n) {
            return false;
        }
        match self.id {
            CACHE => values.contains(&n) || (values.contains(&0) && values.contains(&u32::MAX)),
            FPS => values.contains(&0) && values.contains(&1023) && n <= 1023,
            LOD => values.contains(&0xffffff80) && values.contains(&128) && n <= 128,
            _ => values.contains(&n),
        }
    }
    pub fn display(&self, n: u32) -> String {
        let on = || tr!("Ativado", "On", "Activado");
        let off = || tr!("Desativado", "Off", "Desactivado");
        match (self.id, n) {
            (QUALITY, 20) => tr!("Alto desempenho", "High performance", "Alto rendimiento"),
            (QUALITY, 10) => tr!("Desempenho", "Performance", "Rendimiento"),
            (QUALITY, 0) => tr!("Qualidade", "Quality", "Calidad"),
            (QUALITY, 0xfffffff6) => tr!("Alta qualidade", "High quality", "Alta calidad"),
            (CACHE, u32::MAX) => tr!("Ilimitado", "Unlimited", "Ilimitado"),
            (CACHE, CACHE_DEFAULT) => tr!(
                "Padrão do SDK NVIDIA",
                "NVIDIA SDK default",
                "Predeterminado del SDK NVIDIA"
            ),
            (POWER, 0) => tr!("Adaptativo", "Adaptive", "Adaptativo"),
            (POWER, 1) => tr!(
                "Desempenho máximo",
                "Maximum performance",
                "Rendimiento máximo"
            ),
            (POWER, 2) | (ANISO, 1) => tr!("Driver", "Driver", "Controlador"),
            (SYNC, 0x60925292) | (ANISO, 0) => tr!("Aplicativo", "Application", "Aplicación"),
            (SYNC, 0x08416747) | (THREAD, 2) | (FPS, 0) => off(),
            (SYNC, 0x47814940) => on(),
            (FPS, n) => format!("{n} FPS"),
            (AA, 8) => tr!("Todos • 8", "All • 8", "Todos • 8"),
            (LOD, n) => format!("{}", n as i32),
            (_, 0) => off(),
            (_, 1) => on(),
            _ => format!("0x{n:08X}"),
        }
    }
}
