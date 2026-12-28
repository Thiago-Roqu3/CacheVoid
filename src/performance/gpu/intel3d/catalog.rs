use super::*;
pub(super) const FPS: u32 = 2;
pub(super) const IDS: [u32; 9] = [5, 3, 4, 8, 0, 16, FPS, 6, 7];
pub(super) const COUNT: usize = IDS.len();
fn values(id: u32) -> &'static [i32] {
    match id {
        0 => &[0, 1, 2, 3],
        3 => &[0, 2, 4, 8, 16],
        4 | 5 | 16 => &[0, 1, 2],
        8 => &[0, 1, 2, 4, 8, 16],
        _ => &[],
    }
}
pub(super) fn title(id: u32) -> String {
    match id {
        5 => tr!(
            "Filtragem de texturas",
            "Texture filtering",
            "Filtrado de texturas"
        ),
        3 => tr!(
            "Filtro anisotrópico",
            "Anisotropic filtering",
            "Filtro anisotrópico"
        ),
        4 => "CMAA".into(),
        8 => "MSAA".into(),
        0 => tr!("Ritmo de quadros", "Frame pacing", "Ritmo de fotogramas"),
        16 => tr!("Baixa latência", "Low latency", "Baja latencia"),
        6 => tr!(
            "Tesselação adaptativa",
            "Adaptive tessellation",
            "Teselación adaptativa"
        ),
        7 => tr!(
            "Nitidez do driver",
            "Driver sharpening",
            "Nitidez del controlador"
        ),
        FPS => tr!("Limite de FPS", "Frame limit", "Límite de FPS"),
        _ => unreachable!(),
    }
}

#[repr(C)]
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Setting {
    pub number: i32,
    pub enabled: u32,
}
impl Setting {
    pub fn on(number: i32) -> Self {
        Self { number, enabled: 1 }
    }
    pub fn display(self, id: u32) -> String {
        let off = || tr!("Desligado", "Off", "Desactivado");
        match (id, self.number) {
            (6 | 7, n) if self.enabled == 1 => tr!(
                "Ativo • nível {}",
                "Enabled • level {}",
                "Activo • nivel {}",
                n
            ),
            (6 | 7, _) => off(),
            (FPS, _) if self.enabled == 0 => off(),
            (FPS, n) => format!("{n} FPS"),
            (5, 0) => tr!("Desempenho", "Performance", "Rendimiento"),
            (5, 1) => tr!("Equilibrado", "Balanced", "Equilibrado"),
            (5, 2) => tr!("Qualidade", "Quality", "Calidad"),
            (3 | 8, 0) => tr!("Aplicativo", "Application", "Aplicación"),
            (8, 1) => off(),
            (3 | 8, n) => format!("{n}×"),
            (4, 1) => tr!("Substituir MSAA", "Override MSAA", "Sustituir MSAA"),
            (4, 2) => tr!("Aprimorar", "Enhance", "Mejorar"),
            (0, 1) => tr!("Sem suavização", "No smoothing", "Sin suavizado"),
            (0, 2) => tr!("Suavização máxima", "Maximum smoothing", "Suavizado máximo"),
            (0, 3) => tr!("Competitivo", "Competitive", "Competitivo"),
            (16, 1) => tr!("Ligado", "On", "Activado"),
            (16, 2) => "Boost".into(),
            _ => off(),
        }
    }
    pub fn active(self, id: u32) -> bool {
        match id {
            FPS | 6 | 7 => self.enabled != 0,
            5 => true,
            8 => self.number > 1,
            _ => self.number != 0,
        }
    }
}
#[repr(C)]
#[derive(Default, Clone, Copy, Serialize)]
pub(super) struct Cap {
    pub options: u64,
    pub conflicts: u64,
    pub low: i32,
    pub high: i32,
    pub step: i32,
    pub initial: i32,
}
impl Cap {
    pub fn accepts(self, id: u32, v: Setting) -> bool {
        if matches!(id, 6 | 7) {
            return v.enabled <= 1
                && self.low >= 0
                && self.high <= 1000
                && self.step > 0
                && (self.low..=self.high).contains(&v.number)
                && (v.number - self.low) % self.step == 0;
        }
        if id != FPS {
            return v.enabled == 1
                && values(id).contains(&v.number)
                && self.options & (1u64 << v.number) != 0;
        }
        (0..=1000).contains(&self.low)
            && (self.low..=1000).contains(&self.high)
            && self.step > 0
            && v.enabled <= 1
            && ((v.enabled == 0 && v.number == 0)
                || ((self.low..=self.high).contains(&v.number)
                    && (v.number - self.low) % self.step == 0
                    && v.number > 0))
    }
    pub fn choices(self, id: u32, current: Setting) -> Vec<Setting> {
        if matches!(id, 6 | 7) {
            // Never guess the meaning of a vendor-specific numeric scale.
            let mut choices = vec![Setting {
                enabled: 1 - current.enabled,
                ..current
            }];
            if current.number != self.initial && self.accepts(id, Setting::on(self.initial)) {
                choices.push(Setting::on(self.initial));
            }
            return choices;
        }
        let mut options: Vec<_> = if id == FPS {
            [
                30, 40, 45, 48, 60, 72, 75, 90, 117, 120, 141, 144, 162, 165, 180, 200, 237, 240,
                300, 360, 480,
            ]
            .into_iter()
            .map(Setting::on)
            .collect()
        } else {
            values(id).iter().copied().map(Setting::on).collect()
        };
        if id == FPS && current.enabled == 1 {
            options.push(Setting {
                enabled: 0,
                ..current
            });
        }
        options.retain(|&v| v != current && self.accepts(id, v));
        options
    }
}
