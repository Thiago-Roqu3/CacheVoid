//! PresentMon may report multiple displayed frames per application frame.
//! A display interval is not interchangeable with a CPU or Present interval.
use super::*;

#[derive(Default, Debug)]
pub(super) struct Samples {
    app: usize,
    generated: usize,
    repeated: usize,
    unknown: bool,
    visible: usize,
    visible_ms: f64,
    invalid: bool,
    clicks: usize,
    latency: f64,
    invalid_latency: bool,
}

impl Samples {
    // Return true only for additional frames identified by the capture.
    pub fn record(
        &mut self,
        kind: Option<&str>,
        display: Option<&str>,
        click: Option<&str>,
    ) -> bool {
        let extra = match kind {
            Some("Application") => {
                self.app += 1;
                false
            }
            Some("Intel XeSS-FG" | "AMD AFMF" | "AMD FSR-FG") => {
                self.generated += 1;
                true
            }
            Some("Repeated") => {
                self.repeated += 1;
                true
            }
            _ => {
                self.unknown = true;
                false
            }
        };
        // PresentMon writes NA for rows that were not displayed. Never use
        // their frame time as a substitute for a measured display duration.
        match display {
            Some("NA" | "N/A") | None => {}
            Some(value) => match value.parse::<f64>() {
                Ok(ms) if (0.0..=3600000.).contains(&ms) => {
                    self.visible += usize::from(ms > 0.);
                    self.visible_ms += ms;
                }
                _ => self.invalid = true,
            },
        }
        match click {
            Some("NA" | "N/A" | "") | None => {}
            Some(value) => match value.parse::<f64>() {
                Ok(ms) if (0.0..=3600000.).contains(&ms) => {
                    self.clicks += usize::from(ms > 0.);
                    self.latency += ms;
                }
                _ => self.invalid_latency = true,
            },
        }
        extra
    }
    pub fn mixed_unknown(&self) -> bool {
        self.unknown && (self.generated > 0 || self.repeated > 0)
    }
    pub fn compatible(&self, b: &Self) -> bool {
        self.unknown == b.unknown
            && (self.generated > 0) == (b.generated > 0)
            && (self.repeated > 0) == (b.repeated > 0)
    }
    fn displayed(&self) -> Option<f64> {
        if self.invalid || self.visible < 100 {
            return None;
        }
        let fps = 1000. * self.visible as f64 / self.visible_ms;
        fps.is_finite().then_some(fps)
    }
    fn click(&self) -> Option<f64> {
        if self.clicks == 0 || self.invalid_latency {
            return None;
        }
        Some(self.latency / self.clicks as f64)
    }
    pub fn show(&self, ui: &mut egui::Ui, slot: &str) {
        let types = if self.unknown {
            tr!(
                "Tipo de quadro indisponível",
                "Frame type unavailable",
                "Tipo de fotograma no disponible"
            )
        } else {
            tr!(
                "Jogo {}  ·  Gerados {}  ·  Repetidos {}",
                "Game {}  ·  Generated {}  ·  Repeated {}",
                "Juego {}  ·  Generados {}  ·  Repetidos {}",
                self.app,
                self.generated,
                self.repeated
            )
        };
        let fps = self
            .displayed()
            .map_or_else(|| "—".into(), |n| format!("{n:.1}"));
        ui.label(tr!(
            "{slot}   {types}  ·  FPS exibido {fps}",
            "{slot}   {types}  ·  Displayed FPS {fps}",
            "{slot}   {types}  ·  FPS mostrados {fps}"
        ));
        if let Some(ms) = self.click() {
            ui.weak(tr!(
                "{slot}   Clique até a tela   ·   {ms:.2} ms em {} amostras",
                "{slot}   Click to photon   ·   {ms:.2} ms over {} samples",
                "{slot}   Clic a pantalla   ·   {ms:.2} ms en {} muestras",
                self.clicks
            ));
        }
    }
}

#[test]
fn separates_interpolated_frames_clicks_and_display_times() {
    for kind in ["Intel XeSS-FG", "AMD AFMF", "AMD FSR-FG"] {
        let header = "Application,FrameType,FrameTime,DisplayedTime,CPUBusy,CPUWait,GPUBusy,ClickToPhotonLatency\n";
        let pair = format!("g,Application,16,8,7,1,12,20\ng,{kind},0,8,NA,NA,NA,NA\n");
        let csv = format!("{header}{}", pair.repeat(100));
        let s = parse(&csv).unwrap();
        assert_eq!(s.fps, 62.5);
        assert_eq!(s.workload, [Some(7.), Some(1.), Some(12.)]);
        assert_eq!(s.samples.generated, 100);
        assert_eq!(s.samples.displayed(), Some(125.));
        assert_eq!(s.samples.click(), Some(20.));
        assert_eq!(s.samples.clicks, 100);
        assert!(parse(&csv.replacen(kind, "Unknown", 1)).is_none());
        let other = parse(&csv.replace(kind, "Repeated")).unwrap();
        assert_eq!(other.samples.generated, 0);
        assert!(!s.samples.compatible(&other.samples));
    }
}
#[test]
fn unavailable_or_ambiguous_data_never_becomes_zero() {
    let csv = format!(
        "Application,MsBetweenAppStart,DisplayedTime,GPUBusy,GPULatency\n{}",
        "g,10,NA,4,40\n".repeat(100)
    );
    let s = parse(&csv).unwrap();
    assert!(s.samples.unknown);
    assert_eq!(s.samples.displayed(), None);
    assert_eq!(s.samples.click(), None);
    assert_eq!(s.workload[2], Some(4.));
    assert!(parse(&csv.replace("GPULatency", "MsGPUBusy")).is_none());
    assert!(parse(&csv.replace("GPULatency", "FrameTime")).is_none());
    let csv = csv.replace(",NA,", ",10,");
    assert_eq!(
        parse(&csv.replacen("10,4", "NaN,4", 1))
            .unwrap()
            .samples
            .displayed(),
        None
    );
    assert_eq!(parse(&csv).unwrap().samples.displayed(), Some(100.));
}
