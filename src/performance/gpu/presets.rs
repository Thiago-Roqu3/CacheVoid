use super::{egui, tr};

#[derive(Clone, Copy)]
pub(super) enum Preset {
    Performance,
    Balanced,
    Quality,
    Clear,
}

impl Preset {
    pub fn pick(self, values: [u32; 3]) -> Option<u32> {
        match self {
            Self::Performance => Some(values[0]),
            Self::Balanced => Some(values[1]),
            Self::Quality => Some(values[2]),
            Self::Clear => None,
        }
    }
}

pub(super) fn buttons(ui: &mut egui::Ui) -> Option<Preset> {
    ui.strong(tr!(
        "Perfis de otimização",
        "Optimization presets",
        "Perfiles de optimización"
    ));
    ui.weak(tr!(
        "Substitui a seleção pendente. Revise antes de aplicar.",
        "Replaces pending selections. Review before applying.",
        "Reemplaza la selección pendiente. Revisa antes de aplicar."
    ));
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        for (p, label) in [
            (
                Preset::Performance,
                tr!("Desempenho", "Performance", "Rendimiento"),
            ),
            (
                Preset::Balanced,
                tr!("Equilibrado", "Balanced", "Equilibrado"),
            ),
            (Preset::Quality, tr!("Qualidade", "Quality", "Calidad")),
            (
                Preset::Clear,
                tr!("Limpar seleção", "Clear selection", "Borrar selección"),
            ),
        ] {
            if ui.button(label).clicked() {
                picked = Some(p);
            }
        }
    });
    picked
}
